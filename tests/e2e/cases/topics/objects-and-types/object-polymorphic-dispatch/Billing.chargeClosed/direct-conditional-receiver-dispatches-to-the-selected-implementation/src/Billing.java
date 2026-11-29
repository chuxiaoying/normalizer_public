interface Rate { int cost(int units); }
class Premium implements Rate {
    public int cost(int units) { return 2 * units + 5; }
}
class Standard implements Rate {
    public int cost(int units) { return units + 2; }
}
class Billing {
    static int chargeClosed(boolean priority) {
        Rate premium = new Premium();
        Rate standard = new Standard();
        return (priority ? premium : standard).cost(4);
    }
}
