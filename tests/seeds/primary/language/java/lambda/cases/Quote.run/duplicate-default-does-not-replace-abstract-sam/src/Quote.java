interface Pricing { int total(int quantity); default int total(int quantity) { return 1; } }
class Quote {
    static int run(int units) {
        Pricing price = item -> item + 2;
        return price.total(units);
    }
}
