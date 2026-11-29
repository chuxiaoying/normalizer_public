interface BasicRate {
    default int apply(int value) {
        return value + 1;
    }
}

interface ExtendedRate extends BasicRate {
    default int apply(int value, int surcharge) {
        return value + surcharge;
    }
}

final class LocalRate implements ExtendedRate {}

class Billing {
    static int chargeClosed(int value) {
        ExtendedRate rates = new LocalRate();
        return rates.apply(value) + rates.apply(2, 3);
    }
}
