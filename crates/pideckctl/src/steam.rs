//! Steam for ARM. Valve has a client for it, but only as a beta and without a
//! package, so it is fetched into the home folder of the user the way Valve's
//! own updates do it: a list with checksums, and the archives in it.

use std::fs::{self, File};
use std::io::{IsTerminal, Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use pideck_core::update::sha256_of;

use crate::text::say;

const SITE: &str = "https://client-update.steamstatic.com";
const LIST: &str = "steam_client_publicbeta_linuxarm64";
/// Parts for the first start, the client fetches the rest itself.
const PARTS: [&str; 3] = [
    "bins_linuxarm64_linuxarm64",
    "codecs_linuxarm64_linuxarm64",
    "sdl3_linuxarm64_linuxarm64",
];
const CLIENT: &str = "steamrtarm64/steam";
/// Tells the client which one it is. Written last, so it also tells us that the
/// first start came to its end.
const READY: &str = ".steam-enable-steamrt64-client";
/// The client ends with this to be started again, for example after an update.
const AGAIN: i32 = 42;
const LIMIT: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    file: String,
    sha256: String,
}

/// Reads Valve's list. It has sections in braces with pairs of quoted words.
fn read_list(text: &str) -> Vec<Part> {
    let mut path: Vec<String> = Vec::new();
    let mut last = None;
    let mut found: Vec<(String, String, String)> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['"', '{', '}']) {
        let sign = rest.as_bytes()[at];
        rest = &rest[at + 1..];
        match sign {
            b'{' => path.push(last.take().unwrap_or_default()),
            b'}' => {
                path.pop();
                last = None;
            }
            _ => {
                let Some(end) = rest.find('"') else { break };
                let word = rest[..end].to_owned();
                rest = &rest[end + 1..];
                match last.take() {
                    None => last = Some(word),
                    Some(key) => {
                        let section = path.last().cloned().unwrap_or_default();
                        found.push((section, key, word));
                    }
                }
            }
        }
    }
    let value = |section: &str, key: &str| {
        found
            .iter()
            .find(|(s, k, _)| s == section && k == key)
            .map(|(_, _, v)| v.clone())
    };
    PARTS
        .iter()
        .filter_map(|name| {
            let file = value(name, "file")?;
            let sha256 = value(name, "sha2")?.to_lowercase();
            let sound = file.starts_with(&format!("{name}.zip"))
                && file
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
                && sha256.len() == 64
                && sha256.chars().all(|c| c.is_ascii_hexdigit());
            sound.then_some(Part { file, sha256 })
        })
        .collect()
}

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .context("HOME is not set")
}

fn root() -> Result<PathBuf> {
    Ok(home()?.join(".local/share/Steam"))
}

fn page_size() -> i64 {
    // Safe: only asks for a number.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("pideck/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn fetch(agent: &ureq::Agent, part: &Part, to: &Path) -> Result<()> {
    let response = agent
        .get(&format!("{SITE}/{}", part.file))
        .call()
        .context(say("Valve ist nicht erreichbar", "Valve cannot be reached"))?;
    let size: u64 = response
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut from = response.into_reader().take(LIMIT);
    let mut file = File::create(to)?;
    let mut block = vec![0; 256 * 1024];
    let (mut done, mut shown) = (0u64, u64::MAX);
    let name = part.file.split('.').next().unwrap_or_default();
    loop {
        let read = from.read(&mut block)?;
        if read == 0 {
            break;
        }
        file.write_all(&block[..read])?;
        done += read as u64;
        let percent = (done * 100).checked_div(size).unwrap_or(0);
        if percent != shown {
            shown = percent;
            print!("\r  {name}: {percent} %  ({} MB)", done / 1_000_000);
            std::io::stdout().flush()?;
        }
    }
    println!();
    file.sync_all()?;
    ensure!(
        sha256_of(to)? == part.sha256,
        say(
            "Die Prüfsumme passt nicht, das Archiv wird verworfen",
            "The checksum does not fit, the archive is thrown away"
        )
    );
    Ok(())
}

fn unpack(archive: &Path, to: &Path) -> Result<()> {
    // Refuses paths that lead out of the folder.
    let done = Command::new("bsdtar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(to)
        .status()
        .context("bsdtar")?;
    ensure!(
        done.success(),
        say(
            "Das Archiv ließ sich nicht auspacken",
            "The archive could not be unpacked"
        )
    );
    Ok(())
}

/// Never touches anything but a link that is there already.
fn link(to: &Path, at: &Path) -> Result<()> {
    match fs::symlink_metadata(at) {
        Ok(m) if m.file_type().is_symlink() => fs::remove_file(at)?,
        Ok(_) => return Ok(()),
        Err(_) => {}
    }
    symlink(to, at).with_context(|| at.display().to_string())
}

/// The client asks for a version of this library Debian no longer has.
fn old_names(root: &Path) -> Result<PathBuf> {
    let own = root.join("pideck-libraries");
    fs::create_dir_all(&own)?;
    let system = Path::new("/usr/lib/aarch64-linux-gnu");
    if !system.join("libvpx.so.6").exists() {
        let newest = fs::read_dir(system)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.strip_prefix("libvpx.so."))
                    .is_some_and(|v| v.parse::<u32>().is_ok())
            })
            .max();
        if let Some(newest) = newest {
            link(&newest, &own.join("libvpx.so.6"))?;
        }
    }
    Ok(own)
}

/// What the client expects to find around it.
fn arrange(home: &Path, root: &Path) -> Result<()> {
    ensure!(
        root.join(CLIENT).is_file(),
        say(
            "Im Archiv fehlt das Programm selbst",
            "The program itself is missing in the archive"
        )
    );
    fs::create_dir_all(root.join("package"))?;
    fs::write(root.join("package/beta"), "publicbeta\n")?;
    for name in [
        "steam",
        "steamwebhelper",
        "steamwebhelper.sh",
        "gldriverquery",
        "vulkandriverquery",
        "steamsysinfo",
    ] {
        let file = root.join("steamrtarm64").join(name);
        if let Ok(about) = fs::metadata(&file) {
            let mode = about.permissions().mode() | 0o755;
            fs::set_permissions(&file, fs::Permissions::from_mode(mode))?;
        }
    }
    link(Path::new("steamrtarm64"), &root.join("steamrt64"))?;
    let dot = home.join(".steam");
    fs::create_dir_all(&dot)?;
    link(root, &dot.join("steam"))?;
    link(root, &dot.join("root"))?;
    link(&root.join("linuxarm64"), &dot.join("sdkarm64"))?;
    fs::write(root.join(READY), "")?;
    Ok(())
}

fn set_up(home: &Path, root: &Path) -> Result<()> {
    println!(
        "{}",
        say(
            "Steam wird von Valve geladen. Das passiert nur beim ersten Start.",
            "Steam is being fetched from Valve. This only happens at the first start."
        )
    );
    let agent = agent();
    let list = agent
        .get(&format!("{SITE}/{LIST}"))
        .call()
        .context(say("Valve ist nicht erreichbar", "Valve cannot be reached"))?
        .into_string()?;
    let parts = read_list(&list);
    ensure!(
        parts.iter().any(|p| p.file.starts_with(PARTS[0])),
        say(
            "Valves Liste sieht anders aus als erwartet, Pi-Deck braucht dafür ein Update",
            "Valve's list looks different than expected, Pi-Deck needs an update for it"
        )
    );
    fs::create_dir_all(root)?;
    let archive = root.join("pideck-download.zip");
    for part in &parts {
        let result = fetch(&agent, part, &archive).and_then(|()| unpack(&archive, root));
        let _ = fs::remove_file(&archive);
        result?;
    }
    arrange(home, root)
}

fn client(root: &Path, libraries: &Path) -> Command {
    let runtime = root.join("steamrtarm64");
    let mut paths = vec![runtime.clone(), libraries.to_owned()];
    if let Some(more) = std::env::var_os("LD_LIBRARY_PATH") {
        paths.extend(std::env::split_paths(&more).filter(|p| !p.as_os_str().is_empty()));
    }
    let mut command = Command::new(root.join(CLIENT));
    command.current_dir(root);
    if let Ok(joined) = std::env::join_paths(paths) {
        command.env("LD_LIBRARY_PATH", joined);
    }
    // The graphics of the Pi cannot do what the usual way for Direct3D needs.
    if std::env::var_os("PROTON_USE_WINED3D").is_none() {
        command.env("PROTON_USE_WINED3D", "1");
    }
    command
}

/// Shows the first start in a terminal, there is something to read.
fn in_terminal() -> Result<()> {
    let own = std::env::current_exe()?;
    for (terminal, flag) in [
        ("foot", "-e"),
        ("konsole", "-e"),
        ("lxterminal", "-e"),
        ("x-terminal-emulator", "-e"),
    ] {
        let error = Command::new(terminal)
            .arg(flag)
            .arg(&own)
            .args(["steam", "start"])
            .exec();
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error).context(terminal);
        }
    }
    bail!("{}", say("Kein Terminal gefunden", "No terminal was found"))
}

fn wait_for_enter() {
    if std::io::stdin().is_terminal() {
        println!(
            "\n{}",
            say("Enter schließt das Fenster.", "Enter closes this window.")
        );
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}

pub fn start(address: Option<&str>) -> Result<()> {
    let result = begin(address);
    if let Err(e) = &result {
        eprintln!("\n{e:#}");
        wait_for_enter();
    }
    result
}

fn begin(address: Option<&str>) -> Result<()> {
    // Asked by other programs, so nothing but such an address gets through.
    ensure!(
        address.is_none_or(|a| a.starts_with("steam://") && !a.contains(char::is_whitespace)),
        "not an address of Steam"
    );
    let (home, root) = (home()?, root()?);
    let fresh = !(root.join(CLIENT).exists() && root.join(READY).exists());
    if (fresh || page_size() != 4096) && !std::io::stdin().is_terminal() {
        return in_terminal();
    }
    ensure!(
        page_size() == 4096,
        say(
            "Steam braucht den Kernel mit 4K-Seiten. Du findest ihn in Pi-Deck unter Tuning, Takt.\nEr gilt zuerst nur für einen Start.",
            "Steam needs the kernel with 4K pages. In Pi-Deck it is under Tuning, Clock.\nIt only counts for one start at first."
        )
    );
    if fresh {
        set_up(&home, &root)?;
    }
    let libraries = old_names(&root)?;
    if fresh {
        println!(
            "{}",
            say(
                "Steam holt den Rest selbst, das dauert ein paar Minuten …",
                "Steam fetches the rest itself, this takes a few minutes …"
            )
        );
        let _ = client(&root, &libraries)
            .args(["-deckard", "-exitsteam"])
            .status();
    }
    // An update may change the program itself, so it is started again by us.
    for _ in 0..6 {
        let ended = client(&root, &libraries)
            .args(address)
            .status()
            .with_context(|| root.join(CLIENT).display().to_string())?;
        if ended.code() != Some(AGAIN) {
            ensure!(ended.success() || ended.code().is_none(), "Steam: {ended}");
            break;
        }
    }
    Ok(())
}

/// Leaves the games, they are the largest part and may have cost money.
pub fn remove() -> Result<()> {
    let root = root()?;
    if !root.join(CLIENT).exists() {
        println!("{}", say("Steam ist nicht da.", "Steam is not there."));
        return Ok(());
    }
    for entry in fs::read_dir(&root)?.flatten() {
        let name = entry.file_name();
        if ["steamapps", "userdata", "config"]
            .iter()
            .any(|n| name == *n)
        {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    println!(
        "{} {}",
        say(
            "Der Client ist weg. Spiele und Einstellungen liegen noch in",
            "The client is gone. Games and settings are still in"
        ),
        root.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(name: &str, file: &str, sum: &str) -> String {
        format!(
            "\"linuxarm64\"\n{{\n\t\"version\"\t\t\"1788888888\"\n\t\"other_all\"\n\t{{\n\t\t\"file\"\t\t\"other_all.zip.aa\"\n\t\t\"sha2\"\t\t\"00\"\n\t}}\n\
             \t\"{name}\"\n\t{{\n\t\t\"file\"\t\t\"{file}\"\n\t\t\"size\"\t\t\"1234\"\n\t\t\"sha2\"\t\t\"{sum}\"\n\t\t\"zipvz\"\t\t\"x.vz\"\n\t}}\n}}\n"
        )
    }

    #[test]
    fn reads_the_list_of_valve() {
        let sum = "0F".repeat(32);
        let file = "bins_linuxarm64_linuxarm64.zip.f523fa87fc6b9b5435a5e7370cb0d664ef53b50b";
        let parts = read_list(&list(PARTS[0], file, &sum));
        assert_eq!(
            parts,
            [Part {
                file: file.into(),
                sha256: sum.to_lowercase()
            }]
        );
        for (name, file, sum) in [
            (PARTS[0], "../../bins", &*sum),
            (PARTS[0], "bins_linuxarm64_linuxarm64.zip/../x", &*sum),
            (PARTS[0], file, "12"),
            ("something_else", file, &*sum),
        ] {
            assert!(read_list(&list(name, file, sum)).is_empty(), "{file}");
        }
        for broken in ["", "\"", "}}}}", "{\"a\"{\"b", "<html>\"no\"</html>"] {
            assert!(read_list(broken).is_empty());
        }
    }

    #[test]
    fn arranges_what_the_client_expects() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".local/share/Steam");
        assert!(arrange(home.path(), &root).is_err(), "nothing there yet");
        fs::create_dir_all(root.join("steamrtarm64")).unwrap();
        fs::write(root.join(CLIENT), "#!/bin/sh\n").unwrap();
        // Twice, as after a second download.
        for _ in 0..2 {
            arrange(home.path(), &root).unwrap();
        }
        let mode = fs::metadata(root.join(CLIENT))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111);
        assert_eq!(
            fs::read_link(home.path().join(".steam/root")).unwrap(),
            root
        );
        assert_eq!(
            fs::read_to_string(root.join("package/beta")).unwrap(),
            "publicbeta\n"
        );
        // Somebody's own folder stays.
        let own = home.path().join("own");
        fs::create_dir(&own).unwrap();
        link(&root, &own).unwrap();
        assert!(fs::symlink_metadata(&own).unwrap().is_dir());
    }

    #[test]
    fn gives_the_client_its_libraries() {
        let command = client(Path::new("/s"), Path::new("/l"));
        let value = command
            .get_envs()
            .find(|(k, _)| *k == "LD_LIBRARY_PATH")
            .and_then(|(_, v)| v)
            .unwrap();
        assert!(value.to_string_lossy().starts_with("/s/steamrtarm64:/l"));
    }
}
