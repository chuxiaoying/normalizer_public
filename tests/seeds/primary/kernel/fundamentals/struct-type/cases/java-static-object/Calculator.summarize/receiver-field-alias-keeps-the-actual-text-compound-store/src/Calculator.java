class Indicator { String caption = "delivery"; }
class Desk {
    Indicator active;
    Desk(Indicator active) { this.active = active; }
    void merge(boolean priority) { active.caption += priority ? "/express" : "/regular"; }
}
class Calculator {
    static String summarize(boolean priority) {
        Indicator shared = new Indicator();
        Desk desk = new Desk(shared);
        desk.merge(priority);
        return shared.caption;
    }
}
