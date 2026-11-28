pub const SKILL: &str = "usage/skills/normalizer-preprocess/SKILL.md";

pub fn required(code: &str, location: &str, problem: &str, action: &str) -> String {
    format!("[{code}] kind=PREPROCESS_REQUIRED location={location}\nproblem={problem}\nskill={SKILL}\naction={action}\nresult=not-produced")
}
