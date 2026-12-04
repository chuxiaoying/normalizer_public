package items;

public class Catalog {
    public static int price() {
        try {
            throw new PriceUnavailable();
        } catch (RuntimeException failure) {
            return 12;
        }
    }
}
