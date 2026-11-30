interface Pricing { int total(int quantity); }
class Quote {
    static int run(int units) {
        int surcharge;
        int surcharge = 1;
        Pricing price = item -> item + surcharge;
        return price.total(units);
    }
}
