interface BaseRate {
    int apply(int value);
}

interface AuditedRate {
    int apply(int amount);
}

interface JointRate extends BaseRate, AuditedRate {}

final class LocalRate implements JointRate {
    private final int surcharge;
    LocalRate(int surcharge) { this.surcharge = surcharge; }

    public int apply(int value) {
        return value + surcharge;
    }
}

class Billing {
    static int chargeClosed(int value) {
        JointRate rate = new LocalRate(4);
        return rate.apply(value);
    }
}
