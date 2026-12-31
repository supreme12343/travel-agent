//! Travel Agent: constraint-based itinerary planner.
//! Built-in POI data + greedy scoring, offline, std-only.

use std::collections::HashSet;
use std::env;
use std::process::ExitCode;

#[derive(Debug, Clone)]
struct Poi {
    name: &'static str,
    city: &'static str,
    tags: &'static [&'static str],
    cost: f64,        // entry/activity cost per person, currency units
    hours: f64,       // typical duration
    rating: f64,      // 0..=5
    best_slot: &'static str, // morning | afternoon | evening
}

#[derive(Debug, Clone)]
struct Request {
    city: String,
    days: usize,
    budget: f64,
    interests: Vec<String>,
}

#[derive(Debug)]
struct DayPlan {
    day: usize,
    items: Vec<Poi>,
    cost: f64, // POIs + daily food/transport allowance
}

const DAILY_ALLOWANCE: f64 = 45.0; // food + local transport per day
const SLOTS: [&str; 3] = ["morning", "afternoon", "evening"];

fn catalogue() -> Vec<Poi> {
    let p = |name, city, tags, cost, hours, rating, best_slot| Poi {
        name, city, tags, cost, hours, rating, best_slot,
    };
    vec![
        // Muscat
        p("Sultan Qaboos Grand Mosque", "muscat", &["culture", "history", "architecture"], 0.0, 2.0, 4.9, "morning"),
        p("Mutrah Souq & Corniche", "muscat", &["shopping", "culture", "food"], 10.0, 2.5, 4.6, "evening"),
        p("National Museum of Oman", "muscat", &["history", "culture", "museum"], 8.0, 2.0, 4.7, "afternoon"),
        p("Qurum Beach walk", "muscat", &["nature", "beach", "relax"], 0.0, 2.0, 4.4, "evening"),
        p("Al Alam Palace & forts viewpoint", "muscat", &["history", "architecture", "photo"], 0.0, 1.5, 4.5, "morning"),
        p("Dolphin-watching boat trip", "muscat", &["nature", "adventure", "sea"], 25.0, 3.0, 4.7, "morning"),
        p("Wadi Shab day hike", "muscat", &["nature", "adventure", "hiking"], 30.0, 6.0, 4.8, "morning"),
        p("Royal Opera House tour", "muscat", &["culture", "music", "architecture"], 12.0, 1.5, 4.8, "afternoon"),
        p("Bait Al Zubair Museum", "muscat", &["museum", "history"], 6.0, 1.5, 4.5, "afternoon"),
        p("Old Muscat food crawl", "muscat", &["food", "culture"], 18.0, 2.5, 4.6, "evening"),
        // Dubai
        p("Burj Khalifa observation deck", "dubai", &["architecture", "photo", "iconic"], 45.0, 2.0, 4.8, "evening"),
        p("Al Fahidi historic quarter", "dubai", &["history", "culture"], 0.0, 2.5, 4.6, "morning"),
        p("Dubai Creek abra ride", "dubai", &["culture", "sea", "budget"], 1.0, 1.0, 4.7, "afternoon"),
        p("Desert safari", "dubai", &["adventure", "nature"], 60.0, 6.0, 4.7, "afternoon"),
        p("Museum of the Future", "dubai", &["museum", "tech", "architecture"], 40.0, 2.5, 4.6, "morning"),
        p("Jumeirah Beach", "dubai", &["beach", "relax", "nature"], 0.0, 3.0, 4.5, "morning"),
        p("Gold & Spice Souks", "dubai", &["shopping", "culture"], 5.0, 2.0, 4.4, "evening"),
        p("Global Village", "dubai", &["food", "shopping", "culture"], 8.0, 4.0, 4.6, "evening"),
        // Paris
        p("Eiffel Tower summit", "paris", &["iconic", "architecture", "photo"], 30.0, 2.5, 4.8, "morning"),
        p("Louvre Museum", "paris", &["museum", "art", "history"], 22.0, 4.0, 4.8, "morning"),
        p("Montmartre & Sacre-Coeur", "paris", &["art", "culture", "photo"], 0.0, 3.0, 4.7, "afternoon"),
        p("Seine evening cruise", "paris", &["relax", "photo", "culture"], 18.0, 1.5, 4.6, "evening"),
        p("Le Marais food walk", "paris", &["food", "culture"], 25.0, 2.5, 4.7, "afternoon"),
        p("Musee d'Orsay", "paris", &["museum", "art"], 16.0, 3.0, 4.8, "afternoon"),
        p("Luxembourg Gardens", "paris", &["nature", "relax"], 0.0, 2.0, 4.7, "morning"),
        p("Latin Quarter bookshops", "paris", &["culture", "shopping", "history"], 5.0, 2.0, 4.5, "evening"),
        // Tokyo
        p("Senso-ji Temple, Asakusa", "tokyo", &["culture", "history"], 0.0, 2.0, 4.8, "morning"),
        p("teamLab digital art", "tokyo", &["art", "tech", "museum"], 28.0, 2.5, 4.7, "afternoon"),
        p("Shibuya crossing & scramble", "tokyo", &["iconic", "photo", "shopping"], 0.0, 1.5, 4.6, "evening"),
        p("Tsukiji outer market breakfast", "tokyo", &["food", "culture"], 20.0, 2.0, 4.8, "morning"),
        p("Meiji Shrine & Yoyogi Park", "tokyo", &["nature", "culture", "relax"], 0.0, 2.5, 4.7, "morning"),
        p("Akihabara arcades", "tokyo", &["tech", "shopping", "gaming"], 15.0, 3.0, 4.5, "evening"),
        p("Tokyo National Museum", "tokyo", &["museum", "history", "art"], 8.0, 2.5, 4.6, "afternoon"),
        p("Shinjuku ramen crawl", "tokyo", &["food"], 16.0, 2.0, 4.7, "evening"),
    ]
}

fn known_cities() -> Vec<&'static str> {
    let mut cities: Vec<&'static str> = catalogue().iter().map(|p| p.city).collect();
    cities.sort();
    cities.dedup();
    cities
}

/// Interest match dominates, rating helps, cost penalises slightly so
/// tight budgets naturally prefer free/cheap sights.
fn score(poi: &Poi, interests: &[String]) -> f64 {
    let matches = poi
        .tags
        .iter()
        .filter(|t| interests.iter().any(|i| i == *t))
        .count() as f64;
    matches * 3.0 + poi.rating - poi.cost / 50.0
}

/// Greedy constraint planner: reserve the daily allowance first, then
/// fill up to 3 slots/day with the best-scoring affordable POIs,
/// preferring each POI's best slot. Never repeats a POI.
fn plan(req: &Request) -> Result<Vec<DayPlan>, String> {
    let city = req.city.to_lowercase();
    let mut pool: Vec<Poi> = catalogue()
        .into_iter()
        .filter(|p| p.city == city)
        .collect();
    if pool.is_empty() {
        return Err(format!(
            "no built-in data for '{}'; known cities: {}",
            req.city,
            known_cities().join(", ")
        ));
    }
    if req.days == 0 {
        return Err("days must be at least 1".into());
    }
    let reserve = DAILY_ALLOWANCE * req.days as f64;
    if req.budget < reserve {
        return Err(format!(
            "budget {:.0} does not cover food/transport reserve {:.0} for {} day(s); raise budget or cut days",
            req.budget, reserve, req.days
        ));
    }
    let mut poi_budget = req.budget - reserve;
    pool.sort_by(|a, b| score(b, &req.interests).partial_cmp(&score(a, &req.interests)).unwrap());

    let mut used: HashSet<&'static str> = HashSet::new();
    let mut days: Vec<DayPlan> = Vec::new();
    for day in 1..=req.days {
        let mut items: Vec<Poi> = Vec::new();
        let mut hours = 0.0;
        for slot in SLOTS {
            // Best unused, affordable POI for this slot; fall back to any slot.
            let pick = pool
                .iter()
                .filter(|p| !used.contains(p.name) && p.cost <= poi_budget && hours + p.hours <= 10.0)
                .find(|p| p.best_slot == slot)
                .or_else(|| {
                    pool.iter().find(|p| {
                        !used.contains(p.name) && p.cost <= poi_budget && hours + p.hours <= 10.0
                    })
                });
            if let Some(poi) = pick {
                let poi = poi.clone();
                used.insert(poi.name);
                poi_budget -= poi.cost;
                hours += poi.hours;
                items.push(poi);
            }
        }
        let cost = items.iter().map(|p| p.cost).sum::<f64>() + DAILY_ALLOWANCE;
        days.push(DayPlan { day, items, cost });
    }
    Ok(days)
}

fn render(req: &Request, days: &[DayPlan]) -> String {
    let total: f64 = days.iter().map(|d| d.cost).sum();
    let mut out = String::new();
    out.push_str(&format!(
        "=== {} itinerary: {} day(s), budget {:.0}, interests: {} ===\n",
        req.city,
        req.days,
        req.budget,
        if req.interests.is_empty() { "general".into() } else { req.interests.join(", ") }
    ));
    for d in days {
        out.push_str(&format!("\nDay {} (est. {:.0})\n", d.day, d.cost));
        if d.items.is_empty() {
            out.push_str("  free day — no affordable sights left in catalogue\n");
        }
        for (slot, poi) in SLOTS.iter().zip(d.items.iter()) {
            out.push_str(&format!(
                "  {:<10} {} — {:.1}h, cost {:.0}, rating {:.1} [{}]\n",
                slot, poi.name, poi.hours, poi.cost, poi.rating, poi.tags.join("/")
            ));
        }
        out.push_str(&format!(
            "  {:<10} food + local transport allowance {:.0}\n",
            "all day", DAILY_ALLOWANCE
        ));
    }
    out.push_str(&format!(
        "\nEstimated total {:.0} of {:.0} budget ({} {:.0}).\n",
        total,
        req.budget,
        if total <= req.budget { "under by" } else { "OVER by" },
        (req.budget - total).abs()
    ));
    out
}

fn parse_args(args: &[String]) -> Result<Request, String> {
    let mut req = Request {
        city: "muscat".into(),
        days: 3,
        budget: 300.0,
        interests: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let (flag, val) = match args[i].split_once('=') {
            Some((f, v)) => (f.to_string(), Some(v.to_string())),
            None => (args[i].clone(), None),
        };
        let value = |i: &mut usize| -> Result<String, String> {
            if let Some(v) = &val {
                Ok(v.clone())
            } else {
                *i += 1;
                args.get(*i).cloned().ok_or_else(|| format!("{flag} needs a value"))
            }
        };
        match flag.as_str() {
            "--city" => req.city = value(&mut i)?,
            "--days" => {
                req.days = value(&mut i)?.parse().map_err(|_| "--days must be a number")?;
            }
            "--budget" => {
                req.budget = value(&mut i)?.parse().map_err(|_| "--budget must be a number")?;
            }
            "--interests" => {
                req.interests = value(&mut i)?
                    .split(',')
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "-h" | "--help" => {
                return Err("usage".into());
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
        i += 1;
    }
    Ok(req)
}

fn usage() -> &'static str {
    "Usage: travel-agent [--city muscat|dubai|paris|tokyo] [--days N] [--budget N] [--interests food,history,nature]\n\
     Example: travel-agent --city muscat --days 3 --budget 300 --interests history,food,nature"
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(req) => match plan(&req) {
            Ok(days) => {
                print!("{}", render(&req, &days));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("cannot plan: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) if e == "usage" => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}\n{}", usage());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(city: &str, days: usize, budget: f64, interests: &[&str]) -> Request {
        Request {
            city: city.into(),
            days,
            budget,
            interests: interests.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn plan_respects_days_budget_and_no_repeats() {
        let r = req("muscat", 3, 300.0, &["history", "food"]);
        let days = plan(&r).unwrap();
        assert_eq!(days.len(), 3);
        let total: f64 = days.iter().map(|d| d.cost).sum();
        assert!(total <= 300.0, "total {total}");
        let mut names: Vec<&str> = days.iter().flat_map(|d| d.items.iter().map(|p| p.name)).collect();
        let before = names.len();
        names.sort();
        names.dedup();
        assert_eq!(before, names.len(), "POI repeated");
        assert!(before >= 6);
    }

    #[test]
    fn interest_match_boosts_score() {
        let pois = catalogue();
        let museum = pois.iter().find(|p| p.name.contains("National Museum of Oman")).unwrap();
        assert!(score(museum, &["history".into()]) > score(museum, &["gaming".into()]));
    }

    #[test]
    fn unknown_city_and_tiny_budget_error() {
        assert!(plan(&req("atlantis", 2, 500.0, &[])).is_err());
        assert!(plan(&req("paris", 5, 100.0, &[])).is_err()); // reserve 225 > 100
    }

    #[test]
    fn parses_equals_style_args() {
        let r = parse_args(&["--city=tokyo".into(), "--days=2".into(), "--interests=food,tech".into()]).unwrap();
        assert_eq!(r.city, "tokyo");
        assert_eq!(r.days, 2);
        assert_eq!(r.interests, vec!["food", "tech"]);
    }
}
