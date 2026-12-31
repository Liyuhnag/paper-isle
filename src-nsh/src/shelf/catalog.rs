use super::storage::{Entry, Format, identifier};
use std::sync::LazyLock;

pub struct Work {
    pub entry: Entry,
    pub genre: &'static str,
    pub intro: &'static str,
    pub text: &'static str,
    pub design: usize,
}

pub static WORKS: LazyLock<Vec<Work>> = LazyLock::new(|| {
    [
        (
            "桃花源记",
            "陶渊明",
            "古典",
            "缘溪行，忘路之远近。忽逢桃花林，夹岸数百步。",
            include_str!("../../books/peach.md"),
        ),
        (
            "城市与街道",
            "纸屿编辑部",
            "随笔",
            "从一扇临街的窗开始，重新认识每天经过的那条路。",
            include_str!("../../examples/chapter.md"),
        ),
        (
            "山水唐诗八首",
            "王维 等",
            "诗词",
            "从鹿柴的返景到江心的孤舟，在八首唐诗里寻访山水。",
            include_str!("../../books/poems.md"),
        ),
        (
            "初春的来信",
            "纸屿编辑部",
            "随笔",
            "清晨推开窗，风里带着很淡的青草香。",
            include_str!("../../examples/letter.md"),
        ),
        (
            "海边的钟表铺",
            "纸屿编辑部",
            "小说",
            "修了三十年钟，只有一位客人嫌我的钟太准。",
            include_str!("../../books/clocks.md"),
        ),
        (
            "前赤壁赋",
            "苏轼",
            "古典",
            "清风徐来，水波不兴。与苏子同游月下的赤壁。",
            include_str!("../../books/cliff.md"),
        ),
        (
            "林间录音手记",
            "纸屿编辑部",
            "随笔",
            "桥边的溪水、屋檐的雨滴，一个清晨的声音档案。",
            include_str!("../../books/forest.md"),
        ),
        (
            "兰亭集序",
            "王羲之",
            "古典",
            "暮春之初，曲水流觞。一场雅集和一次关于时间的回望。",
            include_str!("../../books/orchid.md"),
        ),
        (
            "末班电车",
            "纸屿编辑部",
            "小说",
            "终点站的最后一位乘客，在等一场两分钟的电影。",
            include_str!("../../books/night.md"),
        ),
        (
            "小石潭记",
            "柳宗元",
            "古典",
            "隔篁竹，闻水声。如同一幅可以走进去的山水小景。",
            include_str!("../../books/pond.md"),
        ),
        (
            "月下五首",
            "李白 等",
            "诗词",
            "静夜、远方与故乡。五首写给月亮的诗。",
            include_str!("../../books/moon.md"),
        ),
        (
            "湖心亭看雪",
            "张岱",
            "古典",
            "大雪三日，湖中人鸟声俱绝。一叶小舟划开西湖的夜。",
            include_str!("../../books/snow.md"),
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(design, (name, author, genre, intro, text))| {
        let entry = Entry {
            id: crate::files::digest(
                format!("catalog/{}", identifier(text.as_bytes(), Format::Markdown)).as_bytes(),
            ),
            title: name.into(),
            author: author.into(),
            format: Format::Markdown,
            cover: None,
        };
        Work {
            entry,
            genre,
            intro,
            text,
            design,
        }
    })
    .collect()
});

pub fn find(id: &str) -> Option<&'static Work> {
    WORKS.iter().find(|w| w.entry.id == id)
}
