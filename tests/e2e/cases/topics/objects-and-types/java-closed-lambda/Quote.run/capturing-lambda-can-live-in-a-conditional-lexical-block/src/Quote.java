interface Fee {
    int apply(int quantity);
}
class Quote {
    static int run(boolean wholesale) {
        if (wholesale) {
            final int packaging = 4;
            Fee fee = quantity -> quantity + packaging;
            return fee.apply(3);
        }
        return 9;
    }
}
