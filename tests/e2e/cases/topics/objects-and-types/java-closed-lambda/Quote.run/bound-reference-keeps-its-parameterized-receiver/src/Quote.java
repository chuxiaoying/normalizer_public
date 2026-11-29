interface Reader { int get(int units); }
class Tariff<T> {
    final T approval;
    Tariff(T approval) { this.approval = approval; }
    int price(int units) { return 2 * units + (approval != null ? 7 : 2); }
}
class Quote {
    static int run(boolean priority) {
        Tariff<String> tariff = new Tariff<String>(priority ? "accepted" : null);
        Reader pricing = tariff::price;
        return pricing.get(3);
    }
}
