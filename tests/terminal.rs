// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 of 「ログインする」's terminal (4rtofl/Gasho.Installer#23): on Windows, what starts is ssh itself (1),
//! and the destination's name and Claude Code's path arrive as one argument each, whatever is in them (2). The paths
//! the installer uses (3) are in tests/dashboard.rs.

#[cfg(windows)]
mod common;

use gasho_installer::ssh::Ssh;
use gasho_installer::terminal::login_command;

/// A name and a path with signs, spaces and Japanese in them.
const DESTINATION: &str = "開発 & 検証|100%^";
const CLAUDE: &str = "/home/太郎 & 花子/50%|^ \"it's\"/claude";
/// [`CLAUDE`] in quotes for the machine's shell.
const QUOTED: &str = r#"'/home/太郎 & 花子/50%|^ "it'\''s"/claude'"#;

#[test]
fn a_destination_and_a_path_are_one_word_each() {
    let ssh = Ssh::default();
    assert_eq!(
        login_command(&ssh, Some(DESTINATION), CLAUDE),
        ["ssh", "-t", "--", DESTINATION, QUOTED]
    );
    assert_eq!(login_command(&ssh, None, CLAUDE), [CLAUDE]);
}

#[cfg(windows)]
mod on_windows {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};

    use gasho_installer::terminal::{console, login};

    use super::*;

    #[test]
    fn what_starts_is_ssh_with_its_arguments_as_they_are() {
        let command = login_command(&Ssh::default(), Some(DESTINATION), CLAUDE);
        let console = console(&command);
        assert_eq!(console.get_program(), "ssh");
        let args: Vec<&OsStr> = console.get_args().collect();
        assert_eq!(args, ["-t", "--", DESTINATION, QUOTED]);
    }

    #[test]
    fn on_this_computer_what_starts_is_claude_code() {
        let claude = r"C:\Users\太郎 & 花子\.local\bin\claude.exe";
        let console = console(&login_command(&Ssh::default(), None, claude));
        assert_eq!(console.get_program(), claude);
        assert_eq!(console.get_args().count(), 0);
    }

    /// A program in `dir` that writes the arguments it was started with, a line each, to `arguments` beside it.
    fn program(dir: &Path) -> PathBuf {
        let source = dir.join("program.rs");
        fs::write(
            &source,
            r#"fn main() {
    let program = std::env::current_exe().unwrap();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let writing = program.with_file_name("writing");
    std::fs::write(&writing, arguments.join("\n")).unwrap();
    std::fs::rename(&writing, program.with_file_name("arguments")).unwrap();
}
"#,
        )
        .unwrap();
        let program = dir.join("program.exe");
        let made = Command::new("rustc").arg("-o").arg(&program).arg(&source).status();
        assert!(made.unwrap().success(), "{} was not made", program.display());
        program
    }

    /// The arguments [`program`] at `program` was started with, once it has written them.
    fn arguments(program: &Path) -> Vec<String> {
        let file = program.with_file_name("arguments");
        let asked = Instant::now();
        while !file.is_file() {
            assert!(asked.elapsed() < Duration::from_secs(60), "it did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
        let said = fs::read_to_string(&file).unwrap();
        said.lines().map(str::to_owned).collect()
    }

    #[test]
    fn the_arguments_arrive_as_they_are() {
        let program = program(&common::folder("login-ssh"));
        let ssh = Ssh {
            program: program.clone(),
            ..Ssh::default()
        };
        login(&ssh, Some(DESTINATION), CLAUDE).unwrap();
        assert_eq!(arguments(&program), ["-t", "--", DESTINATION, QUOTED]);
    }

    #[test]
    fn claude_code_on_this_computer_starts_from_a_folder_of_any_name() {
        let dir = common::folder("login-here");
        let bin = dir.join("太郎 & 花子 100%^");
        fs::create_dir_all(&bin).unwrap();
        let claude = bin.join("claude.exe");
        fs::copy(program(&dir), &claude).unwrap();
        login(&Ssh::default(), None, claude.to_str().unwrap()).unwrap();
        assert_eq!(arguments(&claude), Vec::<String>::new());
    }
}
