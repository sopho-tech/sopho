#[derive(Debug)]
pub struct QueryResult {
    pub columns: Vec<serde_json::Value>,
    pub data: Vec<serde_json::Value>,
}

pub const POSTGRES_POOL_MAX_CONNECTIONS: u32 = 10;
pub const SQLITE_POOL_MAX_CONNECTIONS: u32 = 4;
pub const DEMO_DATABASE_FILE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/demo/ecommerce.db");
pub const DEMO_POOL_MAX_CONNECTIONS: u32 = 16;
pub const DEMO_QUERY_TIME_LIMIT_SECONDS: u64 = 15;
pub const DEMO_QUERY_PROGRESS_CHECK_INSTRUCTIONS: i32 = 1000;
pub const DEMO_REFUSED_STATEMENT_KEYWORDS: [&str; 4] = ["ATTACH", "DETACH", "VACUUM", "PRAGMA"];
pub const DEMO_POOL_IS_SHARED_MESSAGE: &str =
    "the Sopho demo data connection uses the shared demo pool, not a pool of its own";
pub const DEMO_DATABASE_STATUS_QUERY: &str = "SELECT 1 AS result";
pub const CATALOG_SAMPLE_VALUES_PER_COLUMN: usize = 5;
pub const CATALOG_SAMPLE_COLUMNS_PER_QUERY: usize = 50;
pub const CATALOG_TABLE_FETCH_CONCURRENCY: usize = 8;
pub const CARRIER_GRADE_NAT_FIRST_OCTET: u8 = 100;
pub const CARRIER_GRADE_NAT_SECOND_OCTET_MASK: u8 = 0b1100_0000;
pub const CARRIER_GRADE_NAT_SECOND_OCTET_PREFIX: u8 = 0b0100_0000;
pub const THIS_NETWORK_FIRST_OCTET: u8 = 0;
pub const IPV6_UNIQUE_LOCAL_MASK: u16 = 0xfe00;
pub const IPV6_UNIQUE_LOCAL_PREFIX: u16 = 0xfc00;
pub const IPV6_LINK_LOCAL_MASK: u16 = 0xffc0;
pub const IPV6_LINK_LOCAL_PREFIX: u16 = 0xfe80;
pub const IPV6_SITE_LOCAL_PREFIX: u16 = 0xfec0;
pub const BENCHMARKING_FIRST_OCTET: u8 = 198;
pub const BENCHMARKING_SECOND_OCTET_MASK: u8 = 0b1111_1110;
pub const BENCHMARKING_SECOND_OCTET_PREFIX: u8 = 18;
pub const PROTOCOL_ASSIGNMENTS_OCTETS: [u8; 3] = [192, 0, 0];
pub const RESERVED_FIRST_OCTET_MINIMUM: u8 = 240;
pub const UNIX_SOCKET_HOST_PREFIX: char = '/';
pub const IPV6_LITERAL_OPENING_BRACKET: char = '[';
pub const IPV6_LITERAL_CLOSING_BRACKET: char = ']';
pub const IPV6_NAT64_PREFIX: [u16; 6] = [0x0064, 0xff9b, 0, 0, 0, 0];
