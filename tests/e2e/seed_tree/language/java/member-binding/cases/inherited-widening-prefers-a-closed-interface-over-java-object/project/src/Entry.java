interface Priced { int cost(); }
class Bill implements Priced { public int cost() { return 2; } }
class Base {
    public int pick(Priced item) { return 3; }
}
class Report extends Base {
    public int pick(Object item) { return 20; }
}
class Entry {
    static int run() {
        Bill item = new Bill();
        return new Report().pick(item);
    }
}
