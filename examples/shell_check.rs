//! 开发时自测用：`cargo run --release --example shell_check -- <测试文件夹>`
//! 在测试文件夹里的快捷方式上走一遍：读取 → 换图标 → 恢复。不会碰桌面。
#![allow(dead_code)]

#[allow(dead_code)]
#[path = "../src/i18n.rs"]
mod i18n;
#[path = "../src/ico.rs"]
mod ico;
#[path = "../src/shell.rs"]
mod shell;

fn show(tag: &str, p: &std::path::Path) {
    let s = shell::read(p).expect("读不到快捷方式");
    println!(
        "[{tag}] {} | 状态={:?} | 图标={:?},{} | 目标={} | 有备份={} | 图像={:?}",
        s.name,
        s.status,
        s.icon_path,
        s.icon_index,
        s.target,
        shell::has_backup(p),
        s.image.as_ref().map(|(w, h, _)| (*w, *h))
    );
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("要给测试文件夹"));
    if std::env::args().nth(2).as_deref() == Some("img") {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            println!("{:?} -> {:?}", e.file_name(), shell::shell_image(&e.path(), 64).map(|(w, h, _)| (w, h)));
        }
        return;
    }
    let img = ico::load(&dir.join("test.png")).unwrap();
    let ico_bytes = ico::encode(&ico::master(&img, ico::Style { rounded: true, ..ico::Style::default() }));
    for name in ["坏图标.lnk", "游戏.url"] {
        let p = dir.join(name);
        show("修改前", &p);
        let sc = shell::read(&p).unwrap();
        shell::apply_ico(&sc, &ico_bytes).unwrap();
        show("换图标后", &p);
        let sc = shell::read(&p).unwrap();
        shell::apply_ico(&sc, &ico_bytes).unwrap(); // 再换一次：旧的自制图标应该被删掉
        show("再换一次", &p);
        let sc = shell::read(&p).unwrap();
        shell::restore(&sc).unwrap();
        show("恢复后", &p);
    }
    let lnk = dir.join("坏图标.lnk");
    let sc = shell::read(&lnk).unwrap();
    println!("能改用程序自带图标: {}", sc.can_use_target_icon());
    shell::use_target_icon(&sc).unwrap();
    show("改用自带图标后", &lnk);
    let sc = shell::read(&lnk).unwrap();
    shell::restore(&sc).unwrap();
    show("再恢复", &lnk);
    println!("图标文件夹剩下: {:?}", std::fs::read_dir(shell::icons_dir()).map(|r| r.count()));
    println!("桌面文件夹: {:?}", shell::desktop_dirs());
    let t = std::time::Instant::now();
    let all = shell::scan();
    println!("扫描桌面: {} 个, 用时 {:?}", all.len(), t.elapsed());
    for s in &all {
        println!("  {:?} {} (图像 {})", s.status, s.name, s.image.is_some());
    }
}
