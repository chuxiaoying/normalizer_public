interface Fee {
    int apply(int quantity);
    default int flat(int quantity) { return quantity + 3; }
}
class Quote {
    static int run(int units) {
        Fee fee = quantity -> quantity + 1;
        return fee.flat(units);
    }
}
