use strum::{Display, EnumString, IntoStaticStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumString, IntoStaticStr)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum DemoDataStatus {
    Pending,
    Done,
}

impl DemoDataStatus {
    pub fn as_str(&self) -> &'static str {
        self.into()
    }
}

pub const DEMO_DATA_CLAIM_STALE_AFTER_MINUTES: i64 = 5;
pub const DEMO_CANVAS_NAME: &str = "Ecommerce Sales";
pub const DEMO_CANVAS_DESCRIPTION: &str = "Ecommerce sales analytics";
pub const DEMO_SUGGESTED_QUESTIONS: [&str; 5] = [
    "What is the total revenue for each month?",
    "Which product categories bring in the most revenue?",
    "What share of orders was delivered on time?",
    "How do review scores differ by payment type?",
    "Which customer states place the most orders?",
];
