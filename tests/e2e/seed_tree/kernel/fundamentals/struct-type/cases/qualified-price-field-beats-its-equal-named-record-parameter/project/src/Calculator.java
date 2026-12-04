record Price(int units) {}
final class Receipt {
    final Price price;
    Receipt(Price price) { this.price = price; }
    int billed(Price price) { return this.price.units(); }
}
class Calculator {
    static int summarize() { return new Receipt(new Price(11)).billed(new Price(7)); }
}
