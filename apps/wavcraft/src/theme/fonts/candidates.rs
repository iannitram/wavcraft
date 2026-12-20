use std::path::PathBuf;

/// Candidate groups of OS fallback fonts (M3.11): at most one existing readable font is loaded per
/// group (general Latin/Cyrillic/Greek first, then CJK), never bundled in the repository.
pub(in crate::theme) fn system_fallback_groups() -> Vec<Vec<PathBuf>> {
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts = root.join("Fonts");
        vec![
            vec![fonts.join("segoeui.ttf"), fonts.join("arial.ttf")],
            vec![fonts.join("YuGothR.ttc"), fonts.join("YuGothM.ttc"), fonts.join("msyh.ttc"), fonts.join("malgun.ttf"), fonts.join("meiryo.ttc")],
        ]
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            vec![PathBuf::from("/System/Library/Fonts/SFNS.ttf"), PathBuf::from("/System/Library/Fonts/Helvetica.ttc")],
            vec![
                PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
                PathBuf::from("/System/Library/Fonts/Hiragino Sans GB.ttc"),
                PathBuf::from("/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
            ],
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        vec![
            vec![
                PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"),
            ],
            vec![
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
                PathBuf::from("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.otf"),
                PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"),
            ],
        ]
    }
}
