interface Fee {
    int apply(int quantity);
    
}
class Quote {
    static int run(int units) {
        Fee fee = quantity -> quantity + 1;
        for (;;) { return fee.apply(units); }
    }
}
