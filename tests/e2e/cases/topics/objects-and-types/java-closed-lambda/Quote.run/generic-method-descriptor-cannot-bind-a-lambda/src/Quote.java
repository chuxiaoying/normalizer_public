interface Pricing { <T> int total(int quantity); }
class Quote {
    static int run(int units) {
        Pricing price = item -> item + 2;
        return price.total(units);
    }
}
