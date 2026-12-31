//! Every explained-code page, compiled into the engine (`cargo test` and `xtask check-messages`
//! keep this list complete). Generated from the files in `crates/zeff-engine/codes/`.
//!
//! A build for the browser keeps of each page its title, the first line, and the mark of the
//! whole page, which travels in the help file (`crate::texts_apart`; open decision #481,
//! point 2). A native build has every page whole, as `include_str!` gave it before.

pub const PAGES: &[(&str, &str)] = &[
    (
        "Z0001",
        zeff_registry::text_apart!("../codes/Z0001.md", &[]),
    ),
    (
        "W0101",
        zeff_registry::text_apart!("../codes/W0101.md", &[]),
    ),
    (
        "W0102",
        zeff_registry::text_apart!("../codes/W0102.md", &[]),
    ),
    (
        "W0201",
        zeff_registry::text_apart!("../codes/W0201.md", &[]),
    ),
    (
        "W0202",
        zeff_registry::text_apart!("../codes/W0202.md", &[]),
    ),
    (
        "W0203",
        zeff_registry::text_apart!("../codes/W0203.md", &[]),
    ),
    (
        "W0204",
        zeff_registry::text_apart!("../codes/W0204.md", &[]),
    ),
    (
        "W0205",
        zeff_registry::text_apart!("../codes/W0205.md", &[]),
    ),
    (
        "W0206",
        zeff_registry::text_apart!("../codes/W0206.md", &[]),
    ),
    (
        "W0207",
        zeff_registry::text_apart!("../codes/W0207.md", &[]),
    ),
    (
        "W0208",
        zeff_registry::text_apart!("../codes/W0208.md", &[]),
    ),
    (
        "W0209",
        zeff_registry::text_apart!("../codes/W0209.md", &[]),
    ),
    (
        "W0210",
        zeff_registry::text_apart!("../codes/W0210.md", &[]),
    ),
    (
        "W0211",
        zeff_registry::text_apart!("../codes/W0211.md", &[]),
    ),
    (
        "W0212",
        zeff_registry::text_apart!("../codes/W0212.md", &[]),
    ),
    (
        "W0213",
        zeff_registry::text_apart!("../codes/W0213.md", &[]),
    ),
    (
        "W0214",
        zeff_registry::text_apart!("../codes/W0214.md", &[]),
    ),
    (
        "W0301",
        zeff_registry::text_apart!("../codes/W0301.md", &[]),
    ),
    (
        "W0302",
        zeff_registry::text_apart!("../codes/W0302.md", &[]),
    ),
    (
        "W0303",
        zeff_registry::text_apart!("../codes/W0303.md", &[]),
    ),
    (
        "W0801",
        zeff_registry::text_apart!("../codes/W0801.md", &[]),
    ),
    (
        "W0805",
        zeff_registry::text_apart!("../codes/W0805.md", &[]),
    ),
    (
        "W0401",
        zeff_registry::text_apart!("../codes/W0401.md", &[]),
    ),
    (
        "W0503",
        zeff_registry::text_apart!("../codes/W0503.md", &[]),
    ),
    (
        "W0510",
        zeff_registry::text_apart!("../codes/W0510.md", &[]),
    ),
    (
        "W0511",
        zeff_registry::text_apart!("../codes/W0511.md", &[]),
    ),
    (
        "W0512",
        zeff_registry::text_apart!("../codes/W0512.md", &[]),
    ),
    (
        "W0513",
        zeff_registry::text_apart!("../codes/W0513.md", &[]),
    ),
    (
        "W1001",
        zeff_registry::text_apart!("../codes/W1001.md", &[]),
    ),
    (
        "W1002",
        zeff_registry::text_apart!("../codes/W1002.md", &[]),
    ),
    (
        "W1003",
        zeff_registry::text_apart!("../codes/W1003.md", &[]),
    ),
    (
        "Z0504",
        zeff_registry::text_apart!("../codes/Z0504.md", &[]),
    ),
    (
        "Z0505",
        zeff_registry::text_apart!("../codes/Z0505.md", &[]),
    ),
    (
        "Z0507",
        zeff_registry::text_apart!("../codes/Z0507.md", &[]),
    ),
    (
        "Z0508",
        zeff_registry::text_apart!("../codes/Z0508.md", &[]),
    ),
    (
        "W1004",
        zeff_registry::text_apart!("../codes/W1004.md", &[]),
    ),
    (
        "W1006",
        zeff_registry::text_apart!("../codes/W1006.md", &[]),
    ),
    (
        "W1007",
        zeff_registry::text_apart!("../codes/W1007.md", &[]),
    ),
    (
        "W1008",
        zeff_registry::text_apart!("../codes/W1008.md", &[]),
    ),
    (
        "W1009",
        zeff_registry::text_apart!("../codes/W1009.md", &[]),
    ),
    (
        "W0601",
        zeff_registry::text_apart!("../codes/W0601.md", &[]),
    ),
    (
        "W0602",
        zeff_registry::text_apart!("../codes/W0602.md", &[]),
    ),
    (
        "W0603",
        zeff_registry::text_apart!("../codes/W0603.md", &[]),
    ),
    (
        "W0604",
        zeff_registry::text_apart!("../codes/W0604.md", &[]),
    ),
    (
        "W0701",
        zeff_registry::text_apart!("../codes/W0701.md", &[]),
    ),
    (
        "W0702",
        zeff_registry::text_apart!("../codes/W0702.md", &[]),
    ),
    (
        "W0703",
        zeff_registry::text_apart!("../codes/W0703.md", &[]),
    ),
    (
        "W0704",
        zeff_registry::text_apart!("../codes/W0704.md", &[]),
    ),
    (
        "W0705",
        zeff_registry::text_apart!("../codes/W0705.md", &[]),
    ),
    (
        "W0706",
        zeff_registry::text_apart!("../codes/W0706.md", &[]),
    ),
    (
        "W0707",
        zeff_registry::text_apart!("../codes/W0707.md", &[]),
    ),
    (
        "W0708",
        zeff_registry::text_apart!("../codes/W0708.md", &[]),
    ),
    (
        "W0709",
        zeff_registry::text_apart!("../codes/W0709.md", &[]),
    ),
    (
        "W0710",
        zeff_registry::text_apart!("../codes/W0710.md", &[]),
    ),
    (
        "W0711",
        zeff_registry::text_apart!("../codes/W0711.md", &[]),
    ),
    (
        "Z0101",
        zeff_registry::text_apart!("../codes/Z0101.md", &[]),
    ),
    (
        "Z0102",
        zeff_registry::text_apart!("../codes/Z0102.md", &[]),
    ),
    (
        "Z0103",
        zeff_registry::text_apart!("../codes/Z0103.md", &[]),
    ),
    (
        "Z0105",
        zeff_registry::text_apart!("../codes/Z0105.md", &[]),
    ),
    (
        "Z0106",
        zeff_registry::text_apart!("../codes/Z0106.md", &[]),
    ),
    (
        "Z0107",
        zeff_registry::text_apart!("../codes/Z0107.md", &[]),
    ),
    (
        "Z0108",
        zeff_registry::text_apart!("../codes/Z0108.md", &[]),
    ),
    (
        "Z0109",
        zeff_registry::text_apart!("../codes/Z0109.md", &[]),
    ),
    (
        "Z0110",
        zeff_registry::text_apart!("../codes/Z0110.md", &[]),
    ),
    (
        "Z0111",
        zeff_registry::text_apart!("../codes/Z0111.md", &[]),
    ),
    (
        "Z0203",
        zeff_registry::text_apart!("../codes/Z0203.md", &[]),
    ),
    (
        "Z0204",
        zeff_registry::text_apart!("../codes/Z0204.md", &[]),
    ),
    (
        "Z0205",
        zeff_registry::text_apart!("../codes/Z0205.md", &[]),
    ),
    (
        "Z0206",
        zeff_registry::text_apart!("../codes/Z0206.md", &[]),
    ),
    (
        "Z0207",
        zeff_registry::text_apart!("../codes/Z0207.md", &[]),
    ),
    (
        "Z0208",
        zeff_registry::text_apart!("../codes/Z0208.md", &[]),
    ),
    (
        "Z0209",
        zeff_registry::text_apart!("../codes/Z0209.md", &[]),
    ),
    (
        "Z0210",
        zeff_registry::text_apart!("../codes/Z0210.md", &[]),
    ),
    (
        "Z0211",
        zeff_registry::text_apart!("../codes/Z0211.md", &[]),
    ),
    (
        "Z0212",
        zeff_registry::text_apart!("../codes/Z0212.md", &[]),
    ),
    (
        "Z0213",
        zeff_registry::text_apart!("../codes/Z0213.md", &[]),
    ),
    (
        "Z0214",
        zeff_registry::text_apart!("../codes/Z0214.md", &[]),
    ),
    (
        "Z0215",
        zeff_registry::text_apart!("../codes/Z0215.md", &[]),
    ),
    (
        "Z0216",
        zeff_registry::text_apart!("../codes/Z0216.md", &[]),
    ),
    (
        "Z0217",
        zeff_registry::text_apart!("../codes/Z0217.md", &[]),
    ),
    (
        "Z0218",
        zeff_registry::text_apart!("../codes/Z0218.md", &[]),
    ),
    (
        "Z0219",
        zeff_registry::text_apart!("../codes/Z0219.md", &[]),
    ),
    (
        "Z0220",
        zeff_registry::text_apart!("../codes/Z0220.md", &[]),
    ),
    (
        "Z0221",
        zeff_registry::text_apart!("../codes/Z0221.md", &[]),
    ),
    (
        "Z0222",
        zeff_registry::text_apart!("../codes/Z0222.md", &[]),
    ),
    (
        "Z0223",
        zeff_registry::text_apart!("../codes/Z0223.md", &[]),
    ),
    (
        "Z0224",
        zeff_registry::text_apart!("../codes/Z0224.md", &[]),
    ),
    (
        "Z0225",
        zeff_registry::text_apart!("../codes/Z0225.md", &[]),
    ),
    (
        "Z0226",
        zeff_registry::text_apart!("../codes/Z0226.md", &[]),
    ),
    (
        "Z0301",
        zeff_registry::text_apart!("../codes/Z0301.md", &[]),
    ),
    (
        "Z0302",
        zeff_registry::text_apart!("../codes/Z0302.md", &[]),
    ),
    (
        "Z0303",
        zeff_registry::text_apart!("../codes/Z0303.md", &[]),
    ),
    (
        "Z0304",
        zeff_registry::text_apart!("../codes/Z0304.md", &[]),
    ),
    (
        "Z0305",
        zeff_registry::text_apart!("../codes/Z0305.md", &[]),
    ),
    (
        "Z0306",
        zeff_registry::text_apart!("../codes/Z0306.md", &[]),
    ),
    (
        "Z0307",
        zeff_registry::text_apart!("../codes/Z0307.md", &[]),
    ),
    (
        "Z0308",
        zeff_registry::text_apart!("../codes/Z0308.md", &[]),
    ),
    (
        "Z0309",
        zeff_registry::text_apart!("../codes/Z0309.md", &[]),
    ),
    (
        "Z0310",
        zeff_registry::text_apart!("../codes/Z0310.md", &[]),
    ),
    (
        "Z0311",
        zeff_registry::text_apart!("../codes/Z0311.md", &[]),
    ),
    (
        "Z0312",
        zeff_registry::text_apart!("../codes/Z0312.md", &[]),
    ),
    (
        "Z0313",
        zeff_registry::text_apart!("../codes/Z0313.md", &[]),
    ),
    (
        "Z0314",
        zeff_registry::text_apart!("../codes/Z0314.md", &[]),
    ),
    (
        "Z0315",
        zeff_registry::text_apart!("../codes/Z0315.md", &[]),
    ),
    (
        "Z0316",
        zeff_registry::text_apart!("../codes/Z0316.md", &[]),
    ),
    (
        "Z0317",
        zeff_registry::text_apart!("../codes/Z0317.md", &[]),
    ),
    (
        "Z0318",
        zeff_registry::text_apart!("../codes/Z0318.md", &[]),
    ),
    (
        "Z0319",
        zeff_registry::text_apart!("../codes/Z0319.md", &[]),
    ),
    (
        "Z0320",
        zeff_registry::text_apart!("../codes/Z0320.md", &[]),
    ),
    (
        "Z0321",
        zeff_registry::text_apart!("../codes/Z0321.md", &[]),
    ),
    (
        "Z0322",
        zeff_registry::text_apart!("../codes/Z0322.md", &[]),
    ),
    (
        "Z0323",
        zeff_registry::text_apart!("../codes/Z0323.md", &[]),
    ),
    (
        "Z0401",
        zeff_registry::text_apart!("../codes/Z0401.md", &[]),
    ),
    (
        "Z0402",
        zeff_registry::text_apart!("../codes/Z0402.md", &[]),
    ),
    (
        "Z0403",
        zeff_registry::text_apart!("../codes/Z0403.md", &[]),
    ),
    (
        "Z0404",
        zeff_registry::text_apart!("../codes/Z0404.md", &[]),
    ),
    (
        "Z0405",
        zeff_registry::text_apart!("../codes/Z0405.md", &[]),
    ),
    (
        "Z0406",
        zeff_registry::text_apart!("../codes/Z0406.md", &[]),
    ),
    (
        "Z0407",
        zeff_registry::text_apart!("../codes/Z0407.md", &[]),
    ),
    (
        "Z0408",
        zeff_registry::text_apart!("../codes/Z0408.md", &[]),
    ),
    (
        "Z0409",
        zeff_registry::text_apart!("../codes/Z0409.md", &[]),
    ),
    (
        "Z0410",
        zeff_registry::text_apart!("../codes/Z0410.md", &[]),
    ),
    (
        "Z0411",
        zeff_registry::text_apart!("../codes/Z0411.md", &[]),
    ),
    (
        "Z0412",
        zeff_registry::text_apart!("../codes/Z0412.md", &[]),
    ),
    (
        "Z0413",
        zeff_registry::text_apart!("../codes/Z0413.md", &[]),
    ),
    (
        "Z0414",
        zeff_registry::text_apart!("../codes/Z0414.md", &[]),
    ),
    (
        "Z0415",
        zeff_registry::text_apart!("../codes/Z0415.md", &[]),
    ),
    (
        "Z0416",
        zeff_registry::text_apart!("../codes/Z0416.md", &[]),
    ),
    (
        "Z0417",
        zeff_registry::text_apart!("../codes/Z0417.md", &[]),
    ),
    (
        "Z0418",
        zeff_registry::text_apart!("../codes/Z0418.md", &[]),
    ),
    (
        "Z0419",
        zeff_registry::text_apart!("../codes/Z0419.md", &[]),
    ),
    (
        "Z0420",
        zeff_registry::text_apart!("../codes/Z0420.md", &[]),
    ),
    (
        "Z0421",
        zeff_registry::text_apart!("../codes/Z0421.md", &[]),
    ),
    (
        "Z0422",
        zeff_registry::text_apart!("../codes/Z0422.md", &[]),
    ),
    (
        "Z0423",
        zeff_registry::text_apart!("../codes/Z0423.md", &[]),
    ),
    (
        "Z0601",
        zeff_registry::text_apart!("../codes/Z0601.md", &[]),
    ),
    (
        "Z0602",
        zeff_registry::text_apart!("../codes/Z0602.md", &[]),
    ),
    (
        "Z0603",
        zeff_registry::text_apart!("../codes/Z0603.md", &[]),
    ),
    (
        "Z0604",
        zeff_registry::text_apart!("../codes/Z0604.md", &[]),
    ),
    (
        "Z0609",
        zeff_registry::text_apart!("../codes/Z0609.md", &[]),
    ),
    (
        "Z0610",
        zeff_registry::text_apart!("../codes/Z0610.md", &[]),
    ),
    (
        "Z0611",
        zeff_registry::text_apart!("../codes/Z0611.md", &[]),
    ),
    (
        "Z0605",
        zeff_registry::text_apart!("../codes/Z0605.md", &[]),
    ),
    (
        "Z0606",
        zeff_registry::text_apart!("../codes/Z0606.md", &[]),
    ),
    (
        "Z0607",
        zeff_registry::text_apart!("../codes/Z0607.md", &[]),
    ),
    (
        "Z0608",
        zeff_registry::text_apart!("../codes/Z0608.md", &[]),
    ),
    (
        "Z0612",
        zeff_registry::text_apart!("../codes/Z0612.md", &[]),
    ),
    (
        "Z0613",
        zeff_registry::text_apart!("../codes/Z0613.md", &[]),
    ),
    (
        "Z0701",
        zeff_registry::text_apart!("../codes/Z0701.md", &[]),
    ),
    (
        "Z0702",
        zeff_registry::text_apart!("../codes/Z0702.md", &[]),
    ),
    (
        "Z0704",
        zeff_registry::text_apart!("../codes/Z0704.md", &[]),
    ),
    (
        "Z0705",
        zeff_registry::text_apart!("../codes/Z0705.md", &[]),
    ),
    (
        "Z0706",
        zeff_registry::text_apart!("../codes/Z0706.md", &[]),
    ),
    (
        "Z0707",
        zeff_registry::text_apart!("../codes/Z0707.md", &[]),
    ),
    (
        "Z0708",
        zeff_registry::text_apart!("../codes/Z0708.md", &[]),
    ),
    (
        "Z0709",
        zeff_registry::text_apart!("../codes/Z0709.md", &[]),
    ),
    (
        "Z0710",
        zeff_registry::text_apart!("../codes/Z0710.md", &[]),
    ),
    (
        "Z0711",
        zeff_registry::text_apart!("../codes/Z0711.md", &[]),
    ),
    (
        "Z0712",
        zeff_registry::text_apart!("../codes/Z0712.md", &[]),
    ),
    (
        "Z0713",
        zeff_registry::text_apart!("../codes/Z0713.md", &[]),
    ),
    (
        "Z0714",
        zeff_registry::text_apart!("../codes/Z0714.md", &[]),
    ),
    (
        "Z0715",
        zeff_registry::text_apart!("../codes/Z0715.md", &[]),
    ),
    (
        "Z0716",
        zeff_registry::text_apart!("../codes/Z0716.md", &[]),
    ),
    (
        "Z0717",
        zeff_registry::text_apart!("../codes/Z0717.md", &[]),
    ),
    (
        "Z0718",
        zeff_registry::text_apart!("../codes/Z0718.md", &[]),
    ),
    (
        "Z0719",
        zeff_registry::text_apart!("../codes/Z0719.md", &[]),
    ),
    (
        "Z0720",
        zeff_registry::text_apart!("../codes/Z0720.md", &[]),
    ),
    (
        "Z0721",
        zeff_registry::text_apart!("../codes/Z0721.md", &[]),
    ),
    (
        "Z0722",
        zeff_registry::text_apart!("../codes/Z0722.md", &[]),
    ),
    (
        "Z0723",
        zeff_registry::text_apart!("../codes/Z0723.md", &[]),
    ),
    (
        "Z0801",
        zeff_registry::text_apart!("../codes/Z0801.md", &[]),
    ),
    (
        "Z0803",
        zeff_registry::text_apart!("../codes/Z0803.md", &[]),
    ),
    (
        "Z0804",
        zeff_registry::text_apart!("../codes/Z0804.md", &[]),
    ),
    (
        "Z0802",
        zeff_registry::text_apart!("../codes/Z0802.md", &[]),
    ),
    (
        "Z9001",
        zeff_registry::text_apart!("../codes/Z9001.md", &[]),
    ),
];
