package items;

import items.Catalog;

public class Catalog {
    public static int price() {
        return Catalog.amount();
    }

    private static int amount() { return 12; }
}
