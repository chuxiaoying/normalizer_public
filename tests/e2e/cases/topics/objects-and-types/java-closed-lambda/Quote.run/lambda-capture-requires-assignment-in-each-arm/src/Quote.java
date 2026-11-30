interface Pricing { int total(int quantity); }
class Quote {
    static int run(int units) {
        int surcharge;
        int other;
        if (units < 1) { surcharge = 2;
        } else { other = surcharge;
        } Pricing price = item -> item + surcharge;
        return price.total(units);
    }
}
