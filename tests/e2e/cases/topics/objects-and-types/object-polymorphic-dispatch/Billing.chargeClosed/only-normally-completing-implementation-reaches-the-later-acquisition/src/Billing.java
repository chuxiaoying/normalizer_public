import normalizer.intrinsics.N;

interface Fee { int apply(int value); }

class StoppedFee implements Fee {
    public int apply(int value) {
        N.currentTimeMillis();
        throw new IllegalArgumentException("fee rejected");
    }
}

class ScaledFee implements Fee {
    public int apply(int value) { return value * 2; }
}

class Billing {
    static int chargeClosed(boolean stopped, int value) {
        Fee fee = stopped ? new StoppedFee() : new ScaledFee();
        int result = fee.apply(value);
        N.currentTimeMillis();
        return result;
    }
}
