class Bill {}
class Base {
    public int pick(java.lang.String name, long units) { return 3; }
}
class Report extends Base {
    public int pick(Bill bill, long units) { return 20; }
}
class Entry {
    static int run(String name, int units) {
        return new Report().pick(name, units);
    }
}
