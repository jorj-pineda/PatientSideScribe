//! Calls the linked whisper.cpp without a model and checks the processor
//! baseline set in `.cargo/config.toml`.

#[test]
fn whisper_uses_the_portable_processor_baseline() {
    assert_eq!(whisper_rs::get_whisper_version(), "1.8.3");

    let info = whisper_rs::print_system_info();
    println!("{info}");
    let has = |feature: &str| info.contains(&format!(" {feature} = 1 "));

    #[cfg(target_arch = "aarch64")]
    for feature in ["NEON", "DOTPROD", "FP16_VA"] {
        assert!(has(feature), "missing {feature}: {info}");
    }
    for feature in [
        "MATMUL_INT8",
        "SVE",
        "SME",
        "AVX",
        "AVX2",
        "BMI2",
        "FMA",
        "F16C",
        "AVX_VNNI",
        "AVX512",
    ] {
        assert!(!has(feature), "unexpected {feature}: {info}");
    }
}
