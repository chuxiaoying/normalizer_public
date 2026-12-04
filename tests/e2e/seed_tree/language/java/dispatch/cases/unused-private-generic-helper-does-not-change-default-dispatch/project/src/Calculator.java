interface Pricing {
    default int limit(boolean expedited) {
        return expedited ? 19 : 12;
    }

    private <T> int privateTag(T tag) {
        return 4;
    }
}
class Price implements Pricing {}
class Calculator {
    static int summarize(boolean expedited) {
        Pricing price = new Price();
        return price.limit(expedited);
    }
}
