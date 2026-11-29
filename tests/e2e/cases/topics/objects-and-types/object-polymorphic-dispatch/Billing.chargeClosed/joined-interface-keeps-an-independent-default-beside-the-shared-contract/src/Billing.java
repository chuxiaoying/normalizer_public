interface BaseRate {
    default int localFee() { return 3; }
    int apply(int value);
}

interface AuditedRate {
    int apply(int amount);
    default int auditFee() { return 5; }
}

interface JointRate extends BaseRate, AuditedRate {}

final class LocalRate implements JointRate {
    public int apply(int value) { return value + 2; }
}

class Billing {
    static int chargeClosed(int value) {
        JointRate rate = new LocalRate();
        return rate.apply(value) + 10 * rate.localFee() + rate.auditFee();
    }
}
