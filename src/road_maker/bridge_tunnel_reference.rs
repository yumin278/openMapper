//! Profile and path reference data supplied with the bridge and tunnel specification.

pub(super) const CASES: [(&str, &str, &str); 8] = [
    ("RQ_10,5_2spur_7,5m_Bridge", include_str!("fixtures/RQ_10,5_2spur_7,5m_Bridge.road.json"), r#"
profile str_betonplatten.bmp: (0, -0.65 | u 0, v 0.167) -> (-4.45, -0.65 | u 0.675, v 0.167) -> (-4.95, -0.15 | u 0.758, v 0.167) -> (-4.95, 0.25 | u 0.825, v 0.167) -> (-4.75, 1.1 | u 0.95, v 0.167) -> (-4.65, 1.1 | u 0.93333, v 0.167) -> (-4.45, 0.25 | u 0.80833, v 0.167) -> (-4.05, 0.25 | u 0.766666, v 0.167) -> (-4.05, 0.1 | u 0.741666, v 0.167)
profile str_asphdrk.bmp: (-4.25, 0.25 | u 0.132, v 0.167) -> (-4.25, 0.1 | u 0.066, v 0.167) -> (-4.05, 0.1 | u 0, v 0.167)
profile str_asphdrk.bmp: (-4.05, 0.1 | u 0, v 0.167) -> (-3.95, 0.1 | u 0.033, v 0.167)
profile str_asphdrk_1C.bmp: (-3.95, 0.1 | u 0.05, v 0.167) -> (-3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-3.85, 0.1 | u 0.005, v 0.167) -> (-3.75, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (-3.75, 0.1 | u 0.995, v 0.167) -> (0, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (0, 0.1 | u 0.005, v 0.167) -> (3.75, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (3.75, 0.1 | u 0.05, v 0.167) -> (3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (3.85, 0.1 | u 0.005, v 0.167) -> (3.95, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (3.95, 0.1 | u 0, v 0.167) -> (4.05, 0.1 | u 0.033, v 0.167)
profile str_asphdrk.bmp: (4.05, 0.1 | u 0.132, v 0.167) -> (4.25, 0.1 | u 0.066, v 0.167) -> (4.25, 0.25 | u 0, v 0.167)
profile str_betonplatten.bmp: (4.05, 0.1 | u 0.741666, v 0.167) -> (4.05, 0.25 | u 0.766666, v 0.167) -> (4.45, 0.25 | u 0.80833, v 0.167) -> (4.65, 1.1 | u 0.93333, v 0.167) -> (4.75, 1.1 | u 0.95, v 0.167) -> (4.95, 0.25 | u 0.825, v 0.167) -> (4.95, -0.15 | u 0.758, v 0.167) -> (4.45, -0.65 | u 0.675, v 0.167) -> (0, -0.65 | u 0, v 0.167)
path kind 0, x -1.875, z 0.1, width 3.535, dir 1
path kind 0, x 1.875, z 0.1, width 3.535, dir 0
heightprofile x -4.55 .. -4.35, z 1.1 .. 0.25
heightprofile x -4.35 .. -4.05, z 0.25 .. 0.25
heightprofile x -4.05 .. 4.05, z 0.1 .. 0.1
heightprofile x 4.05 .. 4.35, z 0.25 .. 0.25
heightprofile x 4.35 .. 4.55, z 0.25 .. 1.1
"#),
    ("RQ_10,5_2spur_7,5m_Sidewalk_Bridge", include_str!("fixtures/RQ_10,5_2spur_7,5m_Sidewalk_Bridge.road.json"), r#"
profile str_betonplatten.bmp: (0, -0.65 | u 0, v 0.167) -> (-6.05, -0.65 | u 0.675, v 0.167) -> (-6.65, -0.15 | u 0.758, v 0.167) -> (-6.65, 0.25 | u 0.825, v 0.167) -> (-6.45, 1.1 | u 0.95, v 0.167) -> (-6.35, 1.1 | u 0.93333, v 0.167) -> (-6.15, 0.25 | u 0.80833, v 0.167)
profile str_gehweg02.bmp: (-6.15, 0.25 | u 0.667, v 0.2) -> (-4.15, 0.25 | u 0.973, v 0.2) -> (-4.15, 0.1 | u 0.995, v 0.2)
profile str_asphdrk.bmp: (-4.15, 0.1 | u 0.066, v 0.167) -> (-4.05, 0.1 | u 0, v 0.167)
profile str_asphdrk.bmp: (-4.05, 0.1 | u 0, v 0.167) -> (-3.95, 0.1 | u 0.033, v 0.167)
profile str_asphdrk_1C.bmp: (-3.95, 0.1 | u 0.05, v 0.167) -> (-3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-3.85, 0.1 | u 0.005, v 0.167) -> (-3.75, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (-3.75, 0.1 | u 0.995, v 0.167) -> (0, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (0, 0.1 | u 0.005, v 0.167) -> (3.75, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (3.75, 0.1 | u 0.05, v 0.167) -> (3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (3.85, 0.1 | u 0.005, v 0.167) -> (3.95, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (3.95, 0.1 | u 0, v 0.167) -> (4.05, 0.1 | u 0.033, v 0.167)
profile str_asphdrk.bmp: (4.05, 0.1 | u 0.132, v 0.167) -> (4.15, 0.1 | u 0.066, v 0.167)
profile str_gehweg02.bmp: (4.15, 0.1 | u 0.995, v 0.2) -> (4.15, 0.25 | u 0.973, v 0.2) -> (6.15, 0.25 | u 0.667, v 0.2)
profile str_betonplatten.bmp: (6.15, 0.25 | u 0.80833, v 0.167) -> (6.35, 1.1 | u 0.93333, v 0.167) -> (6.45, 1.1 | u 0.95, v 0.167) -> (6.65, 0.25 | u 0.825, v 0.167) -> (6.65, -0.15 | u 0.758, v 0.167) -> (6.15, -0.65 | u 0.675, v 0.167) -> (0, -0.65 | u 0, v 0.167)
path kind 1, x -4.815, z 0.25, width 1.308, dir 2
path kind 0, x -1.875, z 0.1, width 3.535, dir 1
path kind 0, x 1.875, z 0.1, width 3.535, dir 0
path kind 1, x 4.815, z 0.25, width 1.308, dir 2
heightprofile x -6.35 .. -6.05, z 1.1 .. 0.25
heightprofile x -6.05 .. -4.05, z 0.25 .. 0.25
heightprofile x -4.05 .. 4.05, z 0.1 .. 0.1
heightprofile x 4.05 .. 6.05, z 0.25 .. 0.25
heightprofile x 6.05 .. 6.35, z 0.25 .. 1.1
"#),
    ("RQ_28_Bridge", include_str!("fixtures/RQ_28_Bridge.road.json"), r#"
profile str_betonplatten.bmp: (12.5, 0.1 | u 2.93333, v 0.167) -> (13.25, 0.1 | u 2.63333, v 0.167) -> (13.5, 1.1 | u 2.56666, v 0.167) -> (13.8, 1.1 | u 2.51666, v 0.167) -> (14, 0.25 | u 2.38333, v 0.167) -> (14, -0.15 | u 2.33333, v 0.167) -> (13.5, -0.65 | u 2.25, v 0.167) -> (0, -0.65 | u 0, v 0.167) -> (-13.5, -0.65 | u 2.25, v 0.167) -> (-14, -0.15 | u 2.33333, v 0.167) -> (-14, 0.25 | u 2.38333, v 0.167) -> (-13.8, 1.1 | u 2.51666, v 0.167) -> (-13.5, 1.1 | u 2.56666, v 0.167) -> (-13.25, 0.1 | u 2.63333, v 0.167) -> (-12.5, 0.1 | u 2.93333, v 0.167)
profile str_asphdrk.bmp: (-12.5, 0.1 | u 0.995, v 0.167) -> (-11.25, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (-11.25, 0.1 | u 0.05, v 0.167) -> (-10, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (-10, 0.1 | u 0.05, v 0.167) -> (-9.75, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-9.75, 0.1 | u 0.005, v 0.167) -> (-9.5, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (-9.5, 0.1 | u 0.995, v 0.167) -> (-6, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (-6, 0.1 | u 0.005, v 0.167) -> (-2.5, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (-2.5, 0.1 | u 0.05, v 0.167) -> (-2.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-2.25, 0.1 | u 0.005, v 0.167) -> (-2, 0.1 | u 0.05, v 0.167)
profile str_betonplatten.bmp: (-2, 0.1 | u 0.55, v 0.167) -> (-0.5, 0.25 | u 0.216667, v 0.167) -> (-0.3, 1.1 | u 0.05, v 0.167) -> (0, 1.1 | u 0, v 0.167) -> (0.3, 1.1 | u 0.05, v 0.167) -> (0.5, 0.25 | u 0.216667, v 0.167) -> (2, 0.1 | u 0.55, v 0.167)
profile str_asphdrk_1C.bmp: (2, 0.1 | u 0.05, v 0.167) -> (2.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (2.25, 0.1 | u 0.005, v 0.167) -> (2.5, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (2.5, 0.1 | u 0.995, v 0.167) -> (6, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (6, 0.1 | u 0.005, v 0.167) -> (9.5, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (9.5, 0.1 | u 0.05, v 0.167) -> (9.75, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (9.75, 0.1 | u 0.005, v 0.167) -> (10, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (10, 0.1 | u 0.995, v 0.167) -> (11.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk.bmp: (11.25, 0.1 | u 0.005, v 0.167) -> (12.5, 0.1 | u 0.995, v 0.167)
path kind 0, x -7.75, z 0.1, width 3.093, dir 1
path kind 0, x -4.25, z 0.1, width 3.093, dir 1
path kind 0, x 4.25, z 0.1, width 3.093, dir 0
path kind 0, x 7.75, z 0.1, width 3.093, dir 0
heightprofile x -12.5 .. 12.5, z 0.1 .. 0.1
"#),
    ("RQ_28_EntryExit_Both_Bridge", include_str!("fixtures/RQ_28_EntryExit_Both_Bridge.road.json"), r#"
profile str_betonplatten.bmp: (13.25, 0.1 | u 2.63333, v 0.167) -> (13.5, 1.1 | u 2.56666, v 0.167) -> (13.8, 1.1 | u 2.51666, v 0.167) -> (14, 0.25 | u 2.38333, v 0.167) -> (14, -0.15 | u 2.33333, v 0.167) -> (13.5, -0.65 | u 2.25, v 0.167) -> (0, -0.65 | u 0, v 0.167) -> (-13.5, -0.65 | u 2.25, v 0.167) -> (-14, -0.15 | u 2.33333, v 0.167) -> (-14, 0.25 | u 2.38333, v 0.167) -> (-13.8, 1.1 | u 2.51666, v 0.167) -> (-13.5, 1.1 | u 2.56666, v 0.167) -> (-13.25, 0.1 | u 2.63333, v 0.167)
profile str_asphdrk_1C.bmp: (-13.5, 0.1 | u 0.05, v 0.167) -> (-13.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-13.25, 0.1 | u 0.005, v 0.167) -> (-13, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (-13, 0.1 | u 0.005, v 0.167) -> (-10, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1line.bmp: (-10, 0.1 | u 0.05, v 0.167) -> (-9.75, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (-9.75, 0.1 | u 0.005, v 0.167) -> (-9.5, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (-9.5, 0.1 | u 0.995, v 0.167) -> (-6, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (-6, 0.1 | u 0.005, v 0.167) -> (-2.5, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (-2.5, 0.1 | u 0.05, v 0.167) -> (-2.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-2.25, 0.1 | u 0.005, v 0.167) -> (-2, 0.1 | u 0.05, v 0.167)
profile str_betonplatten.bmp: (-2, 0.1 | u 0.55, v 0.167) -> (-0.5, 0.25 | u 0.216667, v 0.167) -> (-0.3, 1.1 | u 0.05, v 0.167) -> (0, 1.1 | u 0, v 0.167) -> (0.3, 1.1 | u 0.05, v 0.167) -> (0.5, 0.25 | u 0.216667, v 0.167) -> (2, 0.1 | u 0.55, v 0.167)
profile str_asphdrk_1C.bmp: (2, 0.1 | u 0.05, v 0.167) -> (2.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (2.25, 0.1 | u 0.005, v 0.167) -> (2.5, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (2.5, 0.1 | u 0.995, v 0.167) -> (6, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (6, 0.1 | u 0.005, v 0.167) -> (9.5, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1line.bmp: (9.5, 0.1 | u 0.05, v 0.167) -> (9.75, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (9.75, 0.1 | u 0.005, v 0.167) -> (10, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (10, 0.1 | u 0.005, v 0.167) -> (13, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (13, 0.1 | u 0.05, v 0.167) -> (13.25, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (13.25, 0.1 | u 0.005, v 0.167) -> (13.5, 0.1 | u 0.05, v 0.167)
path kind 0, x -11.5, z 0.1, width 2.652, dir 1
path kind 0, x -7.75, z 0.1, width 3.093, dir 1
path kind 0, x -4.25, z 0.1, width 3.093, dir 1
path kind 0, x 4.25, z 0.1, width 3.093, dir 0
path kind 0, x 7.75, z 0.1, width 3.093, dir 0
path kind 0, x 11.5, z 0.1, width 2.652, dir 0
heightprofile x -13.5 .. 13.5, z 0.1 .. 0.1
"#),
    ("RQ_10,5_2spur_7,5m-Tonnel", include_str!("fixtures/RQ_10,5_2spur_7,5m-Tonnel.road.json"), r#"
profile Tonnel_stena.bmp: (5.1, 1.2 | u 1, v 0.2) -> (5.1, 5 | u 0.03, v 0.2) -> (5, 5.1 | u 0, v 0.2)
profile Tonnel_potolok.bmp: (5, 5.1 | u 0.5, v 0.1) -> (0.2, 5.1 | u 1, v 0.1)
profile Tonnel_svet.bmp: (0.2, 5.1 | u 0, v 0.4) -> (0.2, 4.9 | u 0.333333, v 0.4) -> (-0.2, 4.9 | u 0.666667, v 0.4) -> (-0.2, 5.1 | u 1, v 0.4)
profile Tonnel_potolok.bmp: (-0.2, 5.1 | u 0.5, v 0.1) -> (-5, 5.1 | u 1, v 0.1)
profile Tonnel_stena.bmp: (-5, 5.1 | u 0, v 0.2) -> (-5.1, 5 | u 0.03, v 0.2) -> (-5.1, 1.2 | u 1, v 0.2)
profile beton_tonnel.bmp: (-5.1, 1.2 | u 0.17, v 0.2) -> (-4.9, 0.35 | u 0.6, v 0.2) -> (-4.15, 0.1 | u 1, v 0.2)
profile str_asphdrk.bmp: (-4.15, 0.1 | u 0, v 0.167) -> (-4.05, 0.1 | u 0.033, v 0.167)
profile str_asphdrk.bmp: (-4.05, 0.1 | u 0.033, v 0.167) -> (-3.95, 0.1 | u 0, v 0.167)
profile str_asphdrk_1C.bmp: (-3.95, 0.1 | u 0.05, v 0.167) -> (-3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (-3.85, 0.1 | u 0.005, v 0.167) -> (-3.75, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line.bmp: (-3.75, 0.1 | u 0.995, v 0.167) -> (0, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (0, 0.1 | u 0.005, v 0.167) -> (3.75, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C.bmp: (3.75, 0.1 | u 0.05, v 0.167) -> (3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C.bmp: (3.85, 0.1 | u 0.005, v 0.167) -> (3.95, 0.1 | u 0.05, v 0.167)
profile str_asphdrk.bmp: (3.95, 0.1 | u 0, v 0.167) -> (4.05, 0.1 | u 0.033, v 0.167)
profile str_asphdrk.bmp: (4.05, 0.1 | u 0.033, v 0.167) -> (4.15, 0.1 | u 0, v 0.167)
profile beton_tonnel.bmp: (4.15, 0.1 | u 1, v 0.2) -> (4.9, 0.35 | u 0.6, v 0.2) -> (5.1, 1.2 | u 0.17, v 0.2)
path kind 0, x -1.875, z 0.1, width 3.535, dir 1
path kind 3, x 0, z 6.9, width 1, dir 2
path kind 0, x 1.875, z 0.1, width 3.535, dir 0
heightprofile x -4.15 .. 4.15, z 0.1 .. 0.1
"#),
    ("RQ_10,5_2spur_7,5m_Sidewalk-Tonnel", include_str!("fixtures/RQ_10,5_2spur_7,5m_Sidewalk-Tonnel.road.json"), r#"
profile Tonnel_stena.bmp: (6.1, 1.1 | u 1, v 0.2) -> (6.1, 5 | u 0.03, v 0.2) -> (6, 5.1 | u 0, v 0.2)
profile Tonnel_potolok.bmp: (6, 5.1 | u 0.5, v 0.1) -> (0.2, 5.1 | u 1, v 0.1)
profile Tonnel_svet.bmp: (0.2, 5.1 | u 0, v 0.4) -> (0.2, 4.9 | u 0.333333, v 0.4) -> (-0.2, 4.9 | u 0.666667, v 0.4) -> (-0.2, 5.1 | u 1, v 0.4)
profile Tonnel_potolok.bmp: (-0.2, 5.1 | u 0.5, v 0.1) -> (-6, 5.1 | u 1, v 0.1)
profile Tonnel_stena.bmp: (-6, 5.1 | u 0, v 0.2) -> (-6.1, 5 | u 0.03, v 0.2) -> (-6.1, 1.1 | u 1, v 0.2)
profile beton_tonnel.bmp: (-6.1, 1.1 | u 0.17, v 0.2) -> (-5.9, 0.25 | u 0.6, v 0.2)
profile str_gehweg02.bmp: (-5.9, 0.25 | u 0.667, v 0.2) -> (-4.05, 0.25 | u 0.942, v 0.2)
profile blok.bmp: (-4.05, 0.25 | u 0, v 0.334) -> (-4.05, 0.68 | u 0.27, v 0.334) -> (-3.75, 0.68 | u 0.563, v 0.334) -> (-3.75, 0.1 | u 1, v 0.334)
profile str_asphdrk_1line.bmp: (-3.75, 0.1 | u 0.995, v 0.167) -> (0, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line.bmp: (0, 0.1 | u 0.005, v 0.167) -> (3.75, 0.1 | u 0.995, v 0.167)
profile blok.bmp: (3.75, 0.1 | u 1, v 0.334) -> (3.75, 0.68 | u 0.563, v 0.334) -> (4.05, 0.68 | u 0.27, v 0.334) -> (4.05, 0.25 | u 0, v 0.334)
profile str_gehweg02.bmp: (4.05, 0.25 | u 0.942, v 0.2) -> (5.9, 0.25 | u 0.667, v 0.2)
profile beton_tonnel.bmp: (5.9, 0.25 | u 0.6, v 0.2) -> (6.1, 1.1 | u 0.17, v 0.2)
path kind 1, x -4.965, z 0.25, width 1.308, dir 2
path kind 0, x -1.875, z 0.1, width 3.535, dir 1
path kind 3, x 0, z 6.9, width 1, dir 2
path kind 0, x 1.875, z 0.1, width 3.535, dir 0
path kind 1, x 4.965, z 0.25, width 1.308, dir 2
heightprofile x -5.9 .. -4.05, z 0.25 .. 0.25
heightprofile x -4.05 .. -3.75, z 0.68 .. 0.68
heightprofile x -3.75 .. 3.75, z 0.1 .. 0.1
heightprofile x 3.75 .. 4.05, z 0.68 .. 0.68
heightprofile x 4.05 .. 5.9, z 0.25 .. 0.25
"#),
    ("RQ_10,5_2spur_7,5m-Tonnel-END", include_str!("fixtures/RQ_10,5_2spur_7,5m-Tonnel-END.road.json"), r#"
profile beton_tonnel.bmp: (-5.6, 1.2 | u 0, v 0.2) -> (-5.1, 1.2 | u 0.17, v 0.2) -> (-4.9, 0.35 | u 0.6, v 0.2) -> (-4.15, 0.1 | u 1, v 0.2)
profile str_asphdrk2.bmp: (-4.15, 0.1 | u 0, v 0.167) -> (-4.05, 0.1 | u 0.033, v 0.167)
profile str_asphdrk2.bmp: (-4.05, 0.1 | u 0.033, v 0.167) -> (-3.95, 0.1 | u 0, v 0.167)
profile str_asphdrk_1C2.bmp: (-3.95, 0.1 | u 0.05, v 0.167) -> (-3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C2.bmp: (-3.85, 0.1 | u 0.005, v 0.167) -> (-3.75, 0.1 | u 0.05, v 0.167)
profile str_asphdrk_1line2.bmp: (-3.75, 0.1 | u 0.995, v 0.167) -> (0, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line2.bmp: (0, 0.1 | u 0.005, v 0.167) -> (3.75, 0.1 | u 0.995, v 0.167)
profile str_asphdrk_1C2.bmp: (3.75, 0.1 | u 0.05, v 0.167) -> (3.85, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1C2.bmp: (3.85, 0.1 | u 0.005, v 0.167) -> (3.95, 0.1 | u 0.05, v 0.167)
profile str_asphdrk2.bmp: (3.95, 0.1 | u 0, v 0.167) -> (4.05, 0.1 | u 0.033, v 0.167)
profile str_asphdrk2.bmp: (4.05, 0.1 | u 0.033, v 0.167) -> (4.15, 0.1 | u 0, v 0.167)
profile beton_tonnel.bmp: (4.15, 0.1 | u 1, v 0.2) -> (4.9, 0.35 | u 0.6, v 0.2) -> (5.1, 1.2 | u 0.17, v 0.2) -> (5.6, 1.2 | u 0, v 0.2)
path kind 0, x -1.875, z 0.1, width 3.535, dir 1
path kind 0, x 1.875, z 0.1, width 3.535, dir 0
heightprofile x -4.15 .. 4.15, z 0.1 .. 0.1
"#),
    ("RQ_10,5_2spur_7,5m_Sidewalk-Tonnel-END", include_str!("fixtures/RQ_10,5_2spur_7,5m_Sidewalk-Tonnel-END.road.json"), r#"
profile beton_tonnel.bmp: (-6.6, 1.1 | u 0, v 0.2) -> (-6.1, 1.1 | u 0.17, v 0.2) -> (-5.9, 0.25 | u 0.6, v 0.2)
profile str_gehweg022.bmp: (-5.9, 0.25 | u 0.667, v 0.2) -> (-4.05, 0.25 | u 0.942, v 0.2)
profile blok.bmp: (-4.05, 0.25 | u 0, v 0.334) -> (-4.05, 0.68 | u 0.27, v 0.334) -> (-3.75, 0.68 | u 0.563, v 0.334) -> (-3.75, 0.1 | u 1, v 0.334)
profile str_asphdrk_1line2.bmp: (-3.75, 0.1 | u 0.995, v 0.167) -> (0, 0.1 | u 0.005, v 0.167)
profile str_asphdrk_1line2.bmp: (0, 0.1 | u 0.005, v 0.167) -> (3.75, 0.1 | u 0.995, v 0.167)
profile blok.bmp: (3.75, 0.1 | u 1, v 0.334) -> (3.75, 0.68 | u 0.563, v 0.334) -> (4.05, 0.68 | u 0.27, v 0.334) -> (4.05, 0.25 | u 0, v 0.334)
profile str_gehweg022.bmp: (4.05, 0.25 | u 0.942, v 0.2) -> (5.9, 0.25 | u 0.667, v 0.2)
profile beton_tonnel.bmp: (5.9, 0.25 | u 0.6, v 0.2) -> (6.1, 1.1 | u 0.17, v 0.2) -> (6.6, 1.1 | u 0, v 0.2)
path kind 1, x -4.965, z 0.25, width 1.308, dir 2
path kind 0, x -1.875, z 0.1, width 3.535, dir 1
path kind 0, x 1.875, z 0.1, width 3.535, dir 0
path kind 1, x 4.965, z 0.25, width 1.308, dir 2
heightprofile x -5.9 .. -4.05, z 0.25 .. 0.25
heightprofile x -4.05 .. -3.75, z 0.68 .. 0.68
heightprofile x -3.75 .. 3.75, z 0.1 .. 0.1
heightprofile x 3.75 .. 4.05, z 0.68 .. 0.68
heightprofile x 4.05 .. 5.9, z 0.25 .. 0.25
"#),
];
