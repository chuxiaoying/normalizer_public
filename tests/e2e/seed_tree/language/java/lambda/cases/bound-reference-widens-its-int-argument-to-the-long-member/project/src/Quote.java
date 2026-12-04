interface Price {
    long total(int units);
}

class Tariff {
    long quote(long units) {
        return 2147483648L + units;
    }
}

class Quote {
    static long run(boolean bulk) {
        Tariff tariff = new Tariff();
        Price price = tariff::quote;
        return price.total(bulk ? 7 : 4);
    }
}
