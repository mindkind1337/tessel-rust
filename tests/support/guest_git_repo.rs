pub fn outside_commit(root:&std::path::Path,home:&std::path::Path)->String {
    std::fs::write(home.join("empty-git-config"),"").unwrap();
    std::fs::write(root.join("linked.txt"),"linked fixture\n").unwrap();
    let mut first=String::new();
    for args in [vec!["init","-q"],vec!["add","linked.txt"],vec!["-c","user.name=Fixture","-c","user.email=fixture@example.invalid","-c","commit.gpgsign=false","commit","-qm","Outside commit"],vec!["rev-parse","HEAD"],vec!["checkout","--orphan","new-history"],vec!["-c","user.name=Fixture","-c","user.email=fixture@example.invalid","-c","commit.gpgsign=false","commit","-qm","Current history"]] {
        let mut cmd=std::process::Command::new("git");cmd.env_clear();
        for key in ["PATH","SystemRoot","WINDIR","COMSPEC","PATHEXT"] {if let Some(v)=std::env::var_os(key){cmd.env(key,v);}}
        cmd.env("HOME",home).env("USERPROFILE",home).env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL",home.join("empty-git-config")).env("GIT_TERMINAL_PROMPT","0").current_dir(root).args(&args);
        #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
        let output=cmd.output().unwrap();assert!(output.status.success(),"synthetic git failed");
        if args[0]=="rev-parse" {first=String::from_utf8(output.stdout).unwrap().trim().to_owned();}
    }
    assert_eq!(first.len(),40);first
}
