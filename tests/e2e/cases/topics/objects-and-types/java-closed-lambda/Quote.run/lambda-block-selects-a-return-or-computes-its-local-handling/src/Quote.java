interface Fee {
    int quote(int units);
}

class Quote {
    static int run(boolean priority) {
        Fee fee = units -> {
            if (units > 4) return units + 5;
            int handling = 2;
            return units + handling;
        };
        return fee.quote(priority ? 7 : 3);
    }
}
