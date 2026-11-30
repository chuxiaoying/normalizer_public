interface Fee {
    int apply(int quantity);
    
}
class Quote {
    static int run(int units) {
        Fee fee = quantity -> quantity + 1;
        Fee copy = fee; return copy.apply(units);
    }
}
