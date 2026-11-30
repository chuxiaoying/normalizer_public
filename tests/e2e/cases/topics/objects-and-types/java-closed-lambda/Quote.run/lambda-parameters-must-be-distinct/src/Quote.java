interface Pricing { int total(int quantity, int surcharge); }
class Quote {
    static int run(int units) {
        Pricing price = (quantity, quantity) -> quantity;
        return price.total(units, 1);
    }
}
