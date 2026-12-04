class DeliveryRate {
    private static final int HANDLING;
    static { HANDLING = 4; }
    static int fee(int units) { return units + HANDLING; }
}
class Calculator {
    static int summarize(boolean express) {
        return 14 - DeliveryRate.fee(express ? 5 : 2);
    }
}
