interface Pricing { int total(int quantity); }
class Quote { static int run(int units) {
    Pricing price = item -> item + surcharge; int surcharge = 2;
    return price.total(units);
} }
