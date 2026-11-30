interface Fee {
    int apply(int value);
}

class Lookup {
    static native Fee acquire();

    static int read() {
        Fee receiver = Lookup.acquire();
        return receiver.apply(7);
    }
}

class Billing {
    static int chargeClosed() {
        if (false) {
            return Lookup.read();
        }
        return 7;
    }
}
