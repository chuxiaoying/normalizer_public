final class Price { final int units; Price(int units) { this.units = units; } int quote() { return units + 1; } }
final class Receipt {
    final Price price;
    Receipt(Price price) { this.price = price; }
    int billed(Price price) { return this.price.quote(); }
}
class Calculator {
    static int summarize() { return new Receipt(new Price(11)).billed(new Price(7)); }
}
