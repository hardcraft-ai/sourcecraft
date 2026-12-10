// SPDX-License-Identifier: Apache-2.0
//! Where a seller's stock and price of a part are going: the slope of a straight line through
//! the answers of the last weeks (least squares), and the day the stock is gone at that rate.
//! Every answer of a seller is a line of the part's history, so the line is drawn through what
//! was seen, not through the changes only.

use crate::catalog::{num, text};
use crate::json::Json;
use crate::time::days_of;

/// Days of history a trend is read from.
pub const WINDOW_DAYS: f64 = 30.0;
/// Answers and days between the first and the last that a trend needs at least.
const MIN_POINTS: usize = 3;
const MIN_DAYS: f64 = 2.0;

/// Days since 1970-01-01, with the time of day as a fraction, of `2026-11-28T14:05:09Z`.
pub fn day_of(at: &str) -> Option<f64> {
    let d = days_of(at)? as f64;
    let part = |r: std::ops::Range<usize>| at.get(r).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
    Some(d + (part(11..13) * 3600.0 + part(14..16) * 60.0 + part(17..19)) / 86400.0)
}

/// The slope of the least-squares line through the points, per unit of x; None when the points
/// are too few or too close in x to say.
pub fn slope(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() < MIN_POINTS {
        return None;
    }
    let n = points.len() as f64;
    let (mx, my) = (points.iter().map(|p| p.0).sum::<f64>() / n, points.iter().map(|p| p.1).sum::<f64>() / n);
    let span = points.iter().map(|p| p.0).fold(f64::MIN, f64::max) - points.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if span < MIN_DAYS || sxx <= 0.0 {
        return None;
    }
    Some(points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / sxx)
}

/// The price of one piece at the smallest quantity of a history line.
fn first_price(line: &Json) -> Option<f64> {
    line.get("breaks")?.as_arr().first()?.as_arr().get(1)?.as_f64()
}

/// Where one seller's offer of a part is going.
#[derive(Debug, Clone, PartialEq)]
pub struct Trend {
    pub seller: String,
    pub code: String,
    /// Answers in the window, and the days from the first of them to the last.
    pub points: usize,
    pub days: f64,
    pub stock: f64,
    /// Pieces a day: negative when the stock is going down.
    pub stock_per_day: f64,
    /// Days until the stock is gone at this rate, when it is going down.
    pub out_in_days: Option<f64>,
    pub currency: String,
    /// The price of one piece at the smallest quantity, and its change a day.
    pub price: Option<f64>,
    pub price_per_day: Option<f64>,
}

impl Trend {
    pub fn to_json(&self) -> Json {
        let mut j = Json::obj(vec![
            ("seller", self.seller.as_str().into()),
            ("code", self.code.as_str().into()),
            ("points", self.points.into()),
            ("days", ((self.days * 10.0).round() / 10.0).into()),
            ("stock", self.stock.into()),
            ("stock_per_day", self.stock_per_day.into()),
            ("currency", self.currency.as_str().into()),
        ]);
        if let Some(d) = self.out_in_days {
            j.set("out_in_days", d.round().into());
        }
        if let (Some(p), Some(s)) = (self.price, self.price_per_day) {
            j.set("price", p.into());
            j.set("price_per_day", s.into());
        }
        j
    }

    /// One line for a person: `jlcpcb  -11.2 a day, gone in about 60 days  price steady`.
    pub fn say(&self) -> String {
        let stock = if self.stock_per_day.abs() < 0.005 {
            "stock steady".to_string()
        } else {
            format!("stock {:+.1} a day{}", self.stock_per_day, self.out_in_days.map(|d| format!(", gone in about {d:.0} days at this rate")).unwrap_or_default())
        };
        let price = match (self.price, self.price_per_day) {
            (Some(p), Some(s)) if p > 0.0 && (s * 30.0 / p).abs() >= 0.001 => format!("price {:+.1} % a month", s * 30.0 / p * 100.0),
            (Some(_), Some(_)) => "price steady".to_string(),
            _ => String::new(),
        };
        format!("{stock}{}{price}  ({} answers in {:.0} days)", if price.is_empty() { "" } else { ", " }, self.points, self.days)
    }
}

/// The trends of a part's history as it stands on `today` (days since 1970, see `day_of`): one
/// for each seller with enough answers in the window, of the code the seller answered with last.
pub fn trends(history: &[Json], today: f64) -> Vec<Trend> {
    let mut sellers: Vec<String> = Vec::new();
    for h in history {
        let s = text(h, "seller");
        if !s.is_empty() && !sellers.contains(&s) {
            sellers.push(s);
        }
    }
    let mut out = Vec::new();
    for seller in sellers {
        let of_seller: Vec<&Json> = history.iter().filter(|h| text(h, "seller") == seller).collect();
        let Some(last) = of_seller.last() else { continue };
        let code = text(last, "code");
        let seen: Vec<(f64, &Json)> = of_seller.iter().filter(|h| text(h, "code") == code).filter_map(|h| Some((day_of(&text(h, "at"))?, *h))).filter(|(d, _)| today - d <= WINDOW_DAYS).collect();
        let stock: Vec<(f64, f64)> = seen.iter().map(|(d, h)| (*d, num(h, "stock"))).collect();
        let Some(per_day) = slope(&stock) else { continue };
        let now = num(last, "stock");
        let prices: Vec<(f64, f64)> = seen.iter().filter_map(|(d, h)| Some((*d, first_price(h)?))).collect();
        out.push(Trend {
            seller,
            code,
            points: stock.len(),
            days: stock.last().map(|p| p.0).unwrap_or(0.0) - stock.first().map(|p| p.0).unwrap_or(0.0),
            stock: now,
            stock_per_day: per_day,
            out_in_days: (per_day < -0.005 && now > 0.0).then(|| now / -per_day),
            currency: text(last, "currency"),
            price: first_price(last),
            price_per_day: slope(&prices),
        });
    }
    out
}

/// The history as the pages draw it: the last `days` days, one answer a day and seller (the last
/// of the day).
pub fn thinned(history: &[Json], today: f64, days: f64) -> Vec<Json> {
    let mut out: Vec<Json> = Vec::new();
    for h in history {
        let at = text(h, "at");
        let Some(d) = day_of(&at) else { continue };
        if today - d > days {
            continue;
        }
        let same = |o: &Json| text(o, "seller") == text(h, "seller") && text(o, "at").get(..10) == at.get(..10);
        match out.iter().position(same) {
            Some(i) => out[i] = h.clone(),
            None => out.push(h.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(at: &str, seller: &str, code: &str, stock: f64, price: f64) -> Json {
        Json::parse(&format!(r#"{{"at":"{at}","seller":"{seller}","code":"{code}","stock":{stock},"currency":"USD","breaks":[[1,{price}],[10,{}]]}}"#, price / 2.0)).unwrap()
    }

    #[test]
    fn a_falling_stock_says_when_it_is_gone() {
        let today = day_of("2026-12-11T00:00:00Z").unwrap();
        let h = vec![
            line("2026-12-07T06:00:00Z", "shop", "A1", 1000.0, 2.0),
            line("2026-12-08T06:00:00Z", "shop", "A1", 900.0, 2.0),
            line("2026-12-09T06:00:00Z", "shop", "A1", 800.0, 2.2),
            line("2026-12-10T06:00:00Z", "shop", "A1", 700.0, 2.2),
            // Too few answers to say anything of the other seller.
            line("2026-12-09T06:00:00Z", "other", "B1", 5.0, 1.0),
            line("2026-12-10T06:00:00Z", "other", "B1", 50.0, 1.0),
        ];
        let t = trends(&h, today);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].seller.as_str(), t[0].points, t[0].days), ("shop", 4, 3.0));
        assert!((t[0].stock_per_day + 100.0).abs() < 1e-6 && (t[0].out_in_days.unwrap() - 7.0).abs() < 1e-6, "{:?}", t[0]);
        assert!(t[0].price_per_day.unwrap() > 0.0);
        assert!(t[0].say().starts_with("stock -100.0 a day, gone in about 7 days at this rate, price +"), "{}", t[0].say());
        // Answers older than the window, and of a code the seller no longer answers with, are left out.
        let mut old = vec![line("2026-10-01T06:00:00Z", "shop", "A1", 9000.0, 2.0), line("2026-12-06T06:00:00Z", "shop", "OLD", 1.0, 9.0)];
        old.extend(h.clone());
        assert_eq!(trends(&old, today)[0].points, 4);
        // A day apart is not a trend.
        assert!(slope(&[(0.0, 1.0), (0.5, 2.0), (1.0, 3.0)]).is_none());
        assert_eq!(slope(&[(0.0, 5.0), (1.0, 5.0), (2.0, 5.0)]), Some(0.0));
    }

    #[test]
    fn the_pages_get_one_answer_a_day() {
        let today = day_of("2026-12-11T00:00:00Z").unwrap();
        let h = vec![line("2026-01-01T06:00:00Z", "shop", "A1", 1.0, 1.0), line("2026-12-10T06:00:00Z", "shop", "A1", 2.0, 1.0), line("2026-12-10T23:00:00Z", "shop", "A1", 3.0, 1.0), line("2026-12-10T23:00:00Z", "other", "B1", 4.0, 1.0)];
        let t = thinned(&h, today, 180.0);
        assert_eq!(t.iter().map(|l| num(l, "stock")).collect::<Vec<_>>(), vec![3.0, 4.0]);
    }
}
