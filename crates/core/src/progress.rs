//! Work that takes a while: files being copied, downloads, and what is being built. What it is and how far it has got.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Copy,
    Download,
    Build,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub id: String,
    pub kind: Kind,
    /// The file, or the command.
    pub title: String,
    /// 0–1, if anyone knows.
    pub done: Option<f32>,
    /// Bytes that are here, and how many more every second.
    pub size: u64,
    pub speed: u64,
    /// So long it has been going on, in seconds.
    pub seconds: i64,
    /// It has come to an end, and a good one or not.
    pub over: Option<bool>,
    /// Where it can be found: a file, or nothing.
    pub path: String,
    /// The window or the process it belongs to, or 0.
    pub window: isize,
    pub pid: u32,
}

/// The number before or after the only `%`: `45% complete`, `Zu 45 % abgeschlossen`, `%45 tamamlandı`.
pub fn percent(title: &str) -> Option<f32> {
    let at = title.find('%')?;
    let digits = |s: String| s.parse::<u32>().ok().filter(|n| *n <= 100);
    let before: String = title[..at].trim_end().chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    let after: String = title[at + 1..].trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits(before).or_else(|| digits(after)).map(|n| n as f32 / 100.0)
}

/// Browsers write to a file with an ending of their own until all of it is there. What it is going to be called; empty
/// while the browser has not told.
pub fn partial(file: &str) -> Option<String> {
    let name = [".crdownload", ".part", ".opdownload"].iter().find_map(|e| file.strip_suffix(e))?;
    // Firefox puts some signs of its own between the name and the ending.
    let name = match (file.ends_with(".part"), name.split('.').collect::<Vec<_>>().as_slice()) {
        (true, [head @ .., sign, end]) if head.len() == 1 && sign.len() >= 6 => format!("{}.{end}", head[0]),
        _ => name.to_string(),
    };
    let nameless = name.rsplit_once(' ').is_some_and(|(_, n)| n.len() >= 4 && n.chars().all(|c| c.is_ascii_digit())) && !name.contains('.');
    Some(if nameless { String::new() } else { name })
}

/// Follows how fast something grows. Not every look finds more, so the speed changes only little by little.
#[derive(Clone, Copy, Debug, Default)]
pub struct Speed {
    size: u64,
    at: f64,
    speed: f64,
}
impl Speed {
    /// `at` in seconds.
    pub fn look(&mut self, size: u64, at: f64) -> u64 {
        let time = at - self.at;
        if self.at == 0.0 {
            (self.size, self.at) = (size, at);
        } else if time >= 0.5 {
            let now = size.saturating_sub(self.size) as f64 / time;
            self.speed = if self.speed == 0.0 { now } else { self.speed * 0.7 + now * 0.3 };
            (self.size, self.at) = (size, at);
        }
        self.speed as u64
    }
}

/// Programs somebody builds in, by the name of their file.
pub fn workshop(exe: &str) -> bool {
    let e = crate::agents::file_name(exe).to_ascii_lowercase();
    let e = e.strip_suffix(".exe").unwrap_or(&e);
    const ALL: [&str; 25] = [
        "windowsterminal",
        "openconsole",
        "conhost",
        "cmd",
        "powershell",
        "pwsh",
        "wezterm-gui",
        "alacritty",
        "mintty",
        "hyper",
        "tabby",
        "warp",
        "code",
        "code - insiders",
        "cursor",
        "windsurf",
        "zed",
        "devenv",
        "idea64",
        "rustrover64",
        "webstorm64",
        "pycharm64",
        "clion64",
        "goland64",
        "studio64",
    ];
    ALL.contains(&e)
}
/// Seconds until it is all here, going by how fast it has been.
pub fn left(w: &Work) -> Option<i64> {
    let done = w.done.filter(|d| *d > 0.0 && *d < 1.0)?;
    (w.speed > 0 && w.over.is_none()).then(|| (w.size as f64 * (1.0 / done as f64 - 1.0) / w.speed as f64).ceil() as i64)
}

/// Programs that may be building something, by the name of their file.
pub fn may_build(exe: &str) -> bool {
    let e = exe.to_ascii_lowercase();
    let e = e.strip_suffix(".exe").unwrap_or(&e);
    matches!(
        e,
        "cargo"
            | "node"
            | "bun"
            | "deno"
            | "msbuild"
            | "ninja"
            | "cmake"
            | "make"
            | "mingw32-make"
            | "go"
            | "dotnet"
            | "java"
            | "docker"
            | "docker-buildx"
            | "ffmpeg"
            | "pip"
            | "uv"
            | "tar"
            | "7z"
            | "robocopy"
    )
}
/// What a command builds, in a few words; `None` for servers and everything else that just runs.
pub fn build(line: &str) -> Option<String> {
    let words = words(line);
    let (first, rest) = words.split_first()?;
    let name = crate::agents::file_name(first).to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name).to_string();
    // The first word that is not a switch says what to do.
    let verb = |v: &[String]| v.iter().find(|w| !w.starts_with(['-', '+', '/'])).cloned().unwrap_or_default();
    let does = verb(rest);
    let one_of = |all: &[&str]| all.contains(&does.as_str()).then(|| format!("{name} {does}"));
    match name.as_str() {
        "cargo" => one_of(&["build", "b", "test", "t", "check", "clippy", "install", "bench", "doc"]),
        "go" => one_of(&["build", "test", "install", "generate"]),
        "dotnet" => one_of(&["build", "test", "publish", "restore", "pack"]),
        "docker" | "docker-buildx" => one_of(&["build", "buildx", "pull", "push"]),
        "pip" | "uv" => one_of(&["install", "sync"]),
        "cmake" => rest.iter().any(|w| w == "--build").then(|| "cmake --build".into()),
        "msbuild" | "ninja" | "make" | "mingw32-make" | "ffmpeg" | "tar" | "7z" | "robocopy" => Some(name),
        "java" => rest.iter().position(|w| w.contains("GradleWrapperMain")).map(|i| format!("gradle {}", verb(&rest[i + 1..])).trim_end().into()),
        "node" | "bun" | "deno" => {
            let (tool, rest) = if name == "node" {
                let at = rest.iter().position(|w| !w.starts_with('-'))?;
                (script(&rest[at])?, &rest[at + 1..])
            } else {
                (name.clone(), rest)
            };
            let does = verb(rest);
            let runs = rest.iter().skip_while(|w| **w != does).nth(1).filter(|_| matches!(does.as_str(), "run" | "run-script" | "exec" | "x"));
            let job = runs.map_or(does.as_str(), |w| w.as_str());
            // Names of scripts are up to everyone; these all come to an end.
            let ends = |w: &str| w.split([':', '-']).any(|p| matches!(p, "build" | "test" | "lint" | "typecheck" | "compile" | "bundle"));
            match tool.as_str() {
                "npm" | "pnpm" | "yarn" | "bun" | "deno" if matches!(job, "install" | "i" | "ci" | "add") || ends(job) => Some(format!("{tool} {job}")),
                "vite" | "next" | "turbo" | "webpack" | "astro" | "nuxt" if ends(job) => Some(format!("{tool} {job}")),
                "tsc" if !rest.iter().any(|w| w == "-w" || w == "--watch") => Some("tsc".into()),
                "jest" | "eslint" => Some(tool),
                _ => None,
            }
        }
        _ => None,
    }
}
/// The tool behind a script that node runs.
fn script(path: &str) -> Option<String> {
    let p = path.replace('\\', "/").to_lowercase();
    let file = crate::agents::file_name(&p);
    let file = file.rsplit_once('.').map_or(file.as_str(), |f| f.0).to_string();
    Some(match file.as_str() {
        "npm-cli" => "npm".into(),
        "npx-cli" => "npx".into(),
        "yarn" | "yarnpkg" => "yarn".into(),
        "pnpm" | "vite" | "next" | "turbo" | "webpack" | "astro" | "nuxt" | "tsc" | "jest" | "eslint" => file,
        _ => return None,
    })
}
/// The parts of a command line, without their quotes.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    out
}

/// A process that runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    pub exe: String,
}
/// Those of `builders` nobody else among them has started, and that no agent has: the island shows what those do anyway.
pub fn topmost(all: &[Proc], builders: &[u32]) -> Vec<u32> {
    let of = |pid: u32| all.iter().find(|p| p.pid == pid);
    let agent = |exe: &str| {
        let e = exe.to_ascii_lowercase();
        e.starts_with("t3 code") || matches!(e.as_str(), "claude.exe" | "codex.exe")
    };
    let own = |pid: &u32| {
        let mut at = *pid;
        // Numbers are used again, so this can go in circles.
        for _ in 0..32 {
            let Some(p) = of(at).and_then(|p| of(p.parent)).filter(|p| p.pid != 0) else { return true };
            if builders.contains(&p.pid) || agent(&p.exe) {
                return false;
            }
            at = p.pid;
        }
        false
    };
    builders.iter().copied().filter(own).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percents_in_all_languages() {
        for (t, p) in [("45% complete", 0.45), ("Zu 7 % abgeschlossen", 0.07), ("%100 tamamlandı", 1.0), ("已完成 35%", 0.35), ("0% complete", 0.0)] {
            assert_eq!(percent(t), Some(p), "{t}");
        }
        for t in ["", "Copying", "100", "% done", "250% bigger"] {
            assert_eq!(percent(t), None, "{t}");
        }
    }
    #[test]
    fn files_that_are_still_coming() {
        for (f, n) in [
            ("a.zip.crdownload", "a.zip"),
            ("Unconfirmed 123456.crdownload", ""),
            ("Nicht bestätigt 98765.crdownload", ""),
            ("film.Ab3_x9Zq.mkv.part", "film.mkv"),
            ("x.iso.part", "x.iso"),
            ("my file 2024.pdf.crdownload", "my file 2024.pdf"),
        ] {
            assert_eq!(partial(f).as_deref(), Some(n), "{f}");
        }
        assert_eq!((partial("a.zip"), partial("part")), (None, None));
    }
    #[test]
    fn speed_is_steady() {
        let mut s = Speed::default();
        assert_eq!(s.look(1000, 10.0), 0);
        assert_eq!(s.look(3000, 11.0), 2000);
        assert_eq!(s.look(9000, 11.1), 2000, "too soon to tell");
        assert_eq!(s.look(3000, 12.0), 1400, "nothing came");
    }
    #[test]
    fn what_builds_and_what_only_runs() {
        for (l, b) in [
            (r#""C:\Users\a b\.cargo\bin\cargo.exe" build --release"#, "cargo build"),
            ("cargo +nightly test -p x", "cargo test"),
            (r#""C:\Program Files\nodejs\node.exe" "C:\Program Files\nodejs\node_modules\npm\bin\npm-cli.js" run build"#, "npm build"),
            (r#"node C:\x\npm-cli.js install react"#, "npm install"),
            (r#"node C:\x\node_modules\vite\bin\vite.js build"#, "vite build"),
            (r#"node C:\x\pnpm.cjs run test:unit"#, "pnpm test:unit"),
            (r"C:\MSBuild\MSBuild.exe a.sln /m", "msbuild"),
            ("cmake --build out", "cmake --build"),
            ("java -cp gradle-wrapper.jar org.gradle.wrapper.GradleWrapperMain assemble", "gradle assemble"),
            ("bun run build", "bun build"),
            ("docker build .", "docker build"),
        ] {
            assert_eq!(build(l).as_deref(), Some(b), "{l}");
        }
        for l in
            ["cargo run", "node server.js", r"node C:\x\npm-cli.js run dev", r"node C:\x\vite.js", "bun dev", "dotnet run", "cmake -S . -B out", "java -jar game.jar", "docker compose up", "node", ""]
        {
            assert_eq!(build(l), None, "{l}");
        }
        assert!(may_build("Cargo.exe") && !may_build("explorer.exe"));
    }
    #[test]
    fn only_the_first_of_a_family_and_none_of_an_agent() {
        let p = |pid, parent, exe: &str| Proc { pid, parent, exe: exe.into() };
        let all = [
            p(1, 0, "explorer.exe"),
            p(2, 1, "WindowsTerminal.exe"),
            p(3, 2, "cargo.exe"),
            p(4, 3, "cargo.exe"),
            p(5, 1, "T3 Code (Beta).exe"),
            p(6, 5, "bash.exe"),
            p(7, 6, "cargo.exe"),
            p(8, 9, "make.exe"),
            p(9, 8, "x.exe"),
        ];
        assert_eq!(topmost(&all, &[3, 4, 7]), [3]);
        assert!(topmost(&all, &[8]).is_empty(), "in circles");
    }
}
