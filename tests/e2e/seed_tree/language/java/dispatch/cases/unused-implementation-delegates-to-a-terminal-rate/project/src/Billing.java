interface Rate {
    int apply(int amount);
}

class Fixed implements Rate {
    public int apply(int amount) {
        return 7;
    }
}

class Delegate implements Rate {
    public int apply(int amount) {
        Rate fixed = new Fixed();
        return fixed.apply(amount) + 100;
    }
}

class Billing {
    static int chargeClosed(int amount) {
        Rate selected = new Fixed();
        return selected.apply(amount);
    }
}
