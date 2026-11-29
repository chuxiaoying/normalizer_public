class Tariff {
    int quote(String label) { return 8; }
    int quote(Object label) { return 3; }
}

class Calculator {
    static int summarize(boolean typed) {
        String label = "priority";
        Object opaque = label;
        if (typed) return new Tariff().quote(label);
        return new Tariff().quote(opaque);
    }
}
