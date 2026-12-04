class Bag {
    Object selected;
}

class Calculator {
    static boolean summarize(Bag incoming) {
        return incoming.selected instanceof String;
    }
}
