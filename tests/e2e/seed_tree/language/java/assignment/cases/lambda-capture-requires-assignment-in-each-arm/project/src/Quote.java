interface Pricing { int total(int quantity); }
class Quote {
    static int run(int units) {
        int surcharge;
        if (units < 1) {
            surcharge = 2;
        }
        Pricing price = item -> item + surcharge;
        return price.total(units);
    }
}
