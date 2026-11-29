interface BaseFee {
    default int base() { return 4; }
}

interface Fee<T> extends BaseFee {
    default int quote(boolean priority) {
        return base() + (priority ? 3 : 0);
    }
}

class ConfiguredFee implements Fee<String> {
    public int base() { return 8; }
}

class Billing {
    static int chargeClosed(boolean priority) {
        Fee<String> fee = new ConfiguredFee();
        return fee.quote(priority);
    }
}
