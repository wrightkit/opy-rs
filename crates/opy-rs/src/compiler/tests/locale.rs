use std::path::Path;

use crate::Compiler;
use workshop_rs::catalog::{Catalog, Kind, Locale};
use workshop_rs::parser;
use workshop_rs::roundtrip::equivalent;

const PINNED_WORKSHOP_LOCALES: &[&str] = &[
    "en-US", "de-DE", "es-ES", "es-MX", "fr-FR", "it-IT", "ja-JP", "ko-KR", "pl-PL", "pt-BR",
    "ru-RU", "th-TH", "tr-TR", "zh-CN", "zh-TW",
];

const LOCALE_SOURCE: &str = r#"globalvar probe

rule "locale surface":
    @Event global
    probe = 1
    disableInspector()
"#;

#[test]
fn forward_compilation_reparses_in_every_pinned_workshop_locale() {
    let compiler = Compiler::new().expect("released Workshop contract must load");
    let catalog = Catalog::builtin().expect("canonical catalog must load");

    let english_locale = Locale::new("en-US");
    let english = compiler
        .compile_source_with_locale(LOCALE_SOURCE, "locale.opy", Path::new("."), &english_locale)
        .expect("English source must compile");
    let english_program = parser::parse(&english.emitted, &catalog, &english_locale)
        .expect("English output must reparse");
    let english_rule = catalog
        .spelling(Kind::Structural, &english_locale, "rule")
        .expect("catalog must expose the English rule spelling");

    for language in PINNED_WORKSHOP_LOCALES {
        let locale = Locale::new(language);
        assert!(
            catalog.supports(&locale),
            "canonical catalog must support pinned locale {language}"
        );
        let artifact = compiler
            .compile_source_with_language(LOCALE_SOURCE, "locale.opy", Path::new("."), language)
            .unwrap_or_else(|error| panic!("{language} must compile: {error}"));
        let program = parser::parse(&artifact.emitted_workshop, &catalog, &locale)
            .unwrap_or_else(|error| panic!("{language} output must reparse: {error}"));
        assert!(
            equivalent(&english_program, &program),
            "{language} output changed canonical Workshop identity"
        );
        let rule = catalog
            .spelling(Kind::Structural, &locale, "rule")
            .unwrap_or_else(|| panic!("catalog must expose the {language} rule spelling"));
        assert!(
            artifact
                .emitted_workshop
                .lines()
                .any(|line| line.starts_with(&format!("{rule} ("))),
            "{language} output did not use its canonical rule spelling: {}",
            artifact.emitted_workshop.lines().next().unwrap_or_default()
        );
        if rule != english_rule {
            assert!(
                !artifact
                    .emitted_workshop
                    .lines()
                    .any(|line| line.starts_with(&format!("{english_rule} ("))),
                "{language} output silently fell back to en-US"
            );
        }
    }
}

#[test]
fn named_map_variant_matches_the_zh_cn_oracle() {
    let source = include_str!(
        "../../../tests/fixtures/corpus/synthetic/settings-map-variant-named/source.opy"
    );
    // Pinned OverPy 9.7.17 output with `--language zh-CN`.
    let reference = "设置
{
    模式
    {
        突击模式
        {
            启用地图
            {
                南极半岛 972777519512068154
            }
        }
    }
}";
    let compiler = Compiler::new().unwrap();
    let catalog = Catalog::builtin_ref().unwrap();
    let locale = Locale::new("zh-CN");
    let artifact = compiler
        .compile_source_with_locale(source, "source.opy", Path::new("."), &locale)
        .expect("named map variant should compile in zh-CN");
    let native = parser::parse(&artifact.emitted, catalog, &locale).unwrap();
    let reference = parser::parse(reference, catalog, &locale).unwrap();
    assert!(equivalent(&native, &reference));
}

const NATIVE_IDENTITY_SOURCE: &str = r#"playervar v

rule "native identities":
    @Event eachPlayer
    eventPlayer.setAllowedHeroes([Hero.ANA])
    eventPlayer.startForcingHero(Hero.ANA)
    eventPlayer.startForcingThrottle(1, 1, 1, 1, 1, 1)
    eventPlayer.stopForcingThrottle()
    stopChasingVariable(eventPlayer.v)
    if eventPlayer.isFiringSecondaryFire():
        return
"#;

#[test]
fn forward_compilation_emits_native_identities_at_the_workshop_boundary() {
    let compiler = Compiler::new().expect("released Workshop contract must load");
    let catalog = Catalog::builtin().expect("canonical catalog must load");
    let locale = Locale::new("en-US");

    let artifact = compiler
        .compile_source_with_locale(
            NATIVE_IDENTITY_SOURCE,
            "native.opy",
            Path::new("."),
            &locale,
        )
        .expect("source must compile");

    for native in [
        "Set Player Allowed Heroes(",
        "Start Forcing Player To Be Hero(",
        "Stop Forcing Throttle(",
        "Stop Chasing Player Variable(",
        "Is Firing Secondary(",
    ] {
        assert!(artifact.emitted.contains(native), "missing {native}");
    }
    for retired in ["Set Allowed Heroes", "Stop Forcing Hero"] {
        assert!(!artifact.emitted.contains(retired), "retired {retired}");
    }
    parser::parse(&artifact.emitted, &catalog, &locale)
        .expect("native output must parse under the canonical catalog");
}

#[test]
fn zh_cn_modify_min_max_uses_the_client_operation_spelling() {
    let source = r#"playervar Test_Score
playervar Mirror

rule "repro":
    @Event eachPlayer
    @Team 2
    @Condition eventPlayer.isAlive()
    eventPlayer.Test_Score = max(eventPlayer.Test_Score, getTotalTimeElapsed() + 8)
    eventPlayer.Test_Score = min(eventPlayer.Test_Score, 4)
    eventPlayer.Mirror = max(eventPlayer.Test_Score, 10)
    eventPlayer.Mirror = min(eventPlayer.Test_Score, 20)
"#;
    let compiler = Compiler::new().expect("released Workshop contract must load");
    let catalog = Catalog::builtin().expect("canonical catalog must load");
    let locale = Locale::new("zh-CN");
    let artifact = compiler
        .compile_source_with_locale(source, "repro.opy", Path::new("."), &locale)
        .expect("min/max assignment must compile in zh-CN");
    // The client's Modify Variable operation slot spells Max/Min 最大/最小
    // (wrightkit/opy-rs#814).
    assert!(
        artifact
            .emitted
            .contains("修改玩家变量(事件玩家, Test_Score, 最大, 加(总计消耗时间, 8));"),
        "{}",
        artifact.emitted
    );
    assert!(
        artifact
            .emitted
            .contains("修改玩家变量(事件玩家, Test_Score, 最小, 4);"),
        "{}",
        artifact.emitted
    );
    // Max(...)/Min(...) values keep 较大/较小.
    assert!(artifact.emitted.contains("较大("), "{}", artifact.emitted);
    assert!(artifact.emitted.contains("较小("), "{}", artifact.emitted);
    parser::parse(&artifact.emitted, &catalog, &locale)
        .expect("zh-CN output must reparse under the canonical catalog");
}
