interface Rate {
    int apply(boolean accept, int value);
}

final class LocalRate implements Rate {
    public int apply(boolean accept, int value) {
        if (!accept) {
            throw new IllegalArgumentException("rejected");
        }
        return value;
    }
}

class Worker {
    int apply(Rate rate, boolean accept, int value) {
        return rate.apply(accept, value);
    }
}

class Billing {
    static int chargeClosed(boolean accept, int value) {
        try {
            return new Worker().apply(new LocalRate(), accept, value);
        } catch (IllegalArgumentException ignored) {
            return 9;
        }
    }
}
