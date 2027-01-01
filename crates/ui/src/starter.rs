use std::{fs, io, path::Path};

/// Create ordinary, editable Markdown files in the application's starter workspace.
pub fn seed(root: &Path) -> io::Result<()> {
    if root.try_exists()? {
        return Ok(());
    }
    fs::create_dir_all(root)?;
    let entries = [
        (
            "Markdown 示例",
            "山间的旧书店",
            "书页里夹着一张褪色的车票。那年夏天，我们沿着山路，在松林尽头发现了一间书店。",
            "书单",
        ),
        (
            "项目文档",
            "北岸的蓝色清晨",
            "六点十五分，湖水刚刚亮起来。沿湖边的小径往北走，风里有潮湿的木头香气。",
            "行李清单",
        ),
        (
            "技术记录",
            "街巷里的尺度",
            "沿着老城的屋檐走，记下窗台、巷道与树影的距离。一个街角也能画出一幅地图。",
            "街道地图",
        ),
        (
            "设计草稿",
            "日落之后的配色",
            "紫灰、深蓝与余晖。取傍晚最后十分钟的光，做一组适合长时间阅读的颜色。",
            "配色索引",
        ),
        (
            "API 参考",
            "森林里的声音",
            "风穿过落叶松的时候，先听到细碎的颤动，接着才是整片山坡的回声。",
            "植物图鉴",
        ),
        (
            "发布计划",
            "海边工作室",
            "留一扇向海的窗，把散落在桌上的文档按阶段重新整理。五月之前完成第一版。",
            "五月安排",
        ),
        (
            "设计规范",
            "纸张与留白",
            "字距决定一行字的节奏，留白决定一页纸的呼吸。从一张旧海报开始观察。",
            "参考资料",
        ),
        (
            "空白模板",
            "冬天的来信",
            "在第一场雪落下之前，写一封信给远方的朋友。山的另一边也许已经是晴天。",
            "未寄出的信",
        ),
    ];
    let images: [&[u8]; 8] = [
        include_bytes!("../assets/0.png"),
        include_bytes!("../assets/1.png"),
        include_bytes!("../assets/2.png"),
        include_bytes!("../assets/3.png"),
        include_bytes!("../assets/4.png"),
        include_bytes!("../assets/5.png"),
        include_bytes!("../assets/6.png"),
        include_bytes!("../assets/7.png"),
    ];
    for (i, (name, title, body, extra)) in entries.iter().enumerate() {
        let folder = root.join(name);
        fs::create_dir(&folder)?;
        fs::write(folder.join("风景.png"), images[i])?;
        let mut files = vec![(*extra, "- [ ] 完善文档\n- [ ] 补充资料")];
        match *name {
            "项目文档" => files.extend([
                ("散步路线", "从渡口步行到灯塔，再沿松林小径返回。"),
                (
                    "旅途开销",
                    "| 项目 | 金额 |\n| --- | ---: |\n| 车票 | 48 |\n| 早餐 | 12 |",
                ),
            ]),
            "API 参考" => files.push(("接口说明", "从参数、返回值与错误码开始整理。")),
            "设计规范" => files.push(("网格练习", "试着把同一页文字排成单栏和双栏。")),
            "设计草稿" => files.push(("雨天的街景", "光线透过水珠，霓虹在柏油路上晕开。")),
            "发布计划" => files.push(("里程碑", "1. 收集想法\n2. 验证设计\n3. 发布第一版")),
            _ => {}
        }
        for (label, content) in files {
            let path = folder.join(format!("{label}.md"));
            fs::write(&path, format!("# {label}\n\n{content}\n"))?;
            fs::File::options()
                .write(true)
                .open(&path)?
                .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))?;
        }
        fs::write(
            folder.join(format!("{title}.md")),
            format!(
                "# {title}\n\n{body}\n\n![风景](风景.png)\n\n## 待办\n\n- [x] 记录今天的见闻\n- [ ] 整理成文\n\n> 点击段落开始编辑，按 Esc 收起源码。\n"
            ),
        )?;
    }
    Ok(())
}
