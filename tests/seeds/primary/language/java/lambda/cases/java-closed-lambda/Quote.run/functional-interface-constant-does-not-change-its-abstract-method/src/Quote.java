interface DeliveryFee {
    int BASE_UNITS = 3;
    int charge(int units);
}
class Quote {
    static int run(boolean priority) {
        int handling = priority ? 7 : 2;
        DeliveryFee fee = units -> 2 * units + handling;
        return fee.charge(DeliveryFee.BASE_UNITS);
    }
}
