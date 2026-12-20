// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! 完了の条件 3: a destination SSH has never connected to (not in known_hosts) is not added by 「＋」, and the message
//! says to run `ssh <行き先>` first. Also which destinations step 1 lists. The tests with ssh run the system's ssh and
//! ssh-keygen, given a config of the test's own: `ssh -G` reads the config and connects to nothing.

mod common;

use gasho_installer::hosts;

#[test]
fn config_hosts_are_those_naming_one_machine() {
    let text = "Host studio gpu-box\n  HostName 10.0.0.5\nHost *.lan !bad\nHost=mac-mini\nMatch host x\n  User y\n\
                include config.d/*\n";
    assert_eq!(hosts::config_hosts(text), ["studio", "gpu-box", "mac-mini"]);
    assert_eq!(hosts::config_includes(text), ["config.d/*"]);
}

#[test]
fn known_hosts_names_are_the_first_name_of_each_line() {
    let text = "studio,10.0.0.5 ssh-ed25519 AAAA\n[far.lan]:2222 ssh-ed25519 AAAA\n|1|abc=|def= ssh-ed25519 AAAA\n\
                @cert-authority *.lan ssh-ed25519 AAAA\n*.corp ssh-rsa AAAA\n!x.lan,y.lan ssh-rsa AAAA\n# a note\n\n";
    assert_eq!(hosts::known_hosts_names(text), ["studio", "ssh://far.lan:2222"]);
}

#[cfg(unix)]
mod with_ssh {
    use std::fs;
    use std::path::Path;

    use gasho_installer::hosts::{self, AddError};
    use gasho_installer::ssh::Ssh;

    use super::common;

    const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIsKRZG0aw5+R7rbcYX+YTVLEjPKFfik4/rrPVmVP5rp";

    /// ssh with a config of `dir`'s own: its known_hosts knows 10.0.0.5 (known-box), [10.0.0.6]:2222 (far-box),
    /// plain.example and github.com, and not 10.0.0.9 (new-box).
    fn ssh(dir: &Path) -> Ssh {
        fs::write(
            dir.join("known_hosts"),
            format!("10.0.0.5 {KEY}\n[10.0.0.6]:2222 {KEY}\nplain.example,10.0.0.7 {KEY}\ngithub.com {KEY}\n"),
        )
        .unwrap();
        let config = dir.join("config");
        fs::write(
            &config,
            format!(
                "Host known-box\n  HostName 10.0.0.5\n  User dev\nHost far-box\n  HostName 10.0.0.6\n  Port 2222\n\
                 Host new-box\n  HostName 10.0.0.9\nHost github.com\n  User git\n\
                 Host *\n  UserKnownHostsFile {d}/known_hosts\n  GlobalKnownHostsFile {d}/global_known_hosts\n",
                d = dir.display()
            ),
        )
        .unwrap();
        Ssh {
            config: Some(config),
            ..Ssh::default()
        }
    }

    #[test]
    fn a_destination_ssh_has_not_connected_to_is_not_added() {
        let ssh = ssh(&common::folder("add-unknown"));

        let error = hosts::check_destination(&ssh, "new-box").unwrap_err();
        assert_eq!(error, AddError::Unknown("new-box".into()));
        assert!(error.to_string().contains("先に端末で ssh new-box を流して"), "{error}");

        let error = hosts::check_destination(&ssh, "dev@10.0.0.99").unwrap_err();
        assert_eq!(error, AddError::Unknown("dev@10.0.0.99".into()));
    }

    #[test]
    fn a_destination_ssh_has_connected_to_is_added() {
        let ssh = ssh(&common::folder("add-known"));

        let added = hosts::check_destination(&ssh, " known-box ").unwrap();
        assert_eq!(added.name, "known-box");
        assert_eq!(added.address(), "dev@10.0.0.5");
        assert_eq!(hosts::check_destination(&ssh, "far-box").unwrap().port, 2222);
        assert!(hosts::check_destination(&ssh, "ops@10.0.0.5").is_ok());
    }

    #[test]
    fn what_ssh_would_take_as_an_option_is_not_a_destination() {
        let ssh = ssh(&common::folder("add-option"));
        assert!(matches!(
            hosts::check_destination(&ssh, "-oProxyCommand=touch x"),
            Err(AddError::Invalid(_))
        ));
        assert_eq!(hosts::check_destination(&ssh, "  "), Err(AddError::Empty));
    }

    #[test]
    fn step_1_lists_the_known_hosts_of_the_config_and_the_others_of_known_hosts() {
        let dir = common::folder("list");
        let ssh = ssh(&dir);
        // new-box is not known, github.com is a Git host, and 10.0.0.5 and [10.0.0.6]:2222 are known-box and far-box.
        let names: Vec<String> = hosts::list(&ssh, &dir).into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["known-box", "far-box", "plain.example"]);
    }
}
