import normalizer.intrinsics.N;

class NotificationRow {
    int accountId;
    @N.Nullable String banner;
}

class NullMemoService {
    static int missingMemoCount(int accountId, @N.Nullable String announcement) {
        NotificationRow[] deliveries;
        /* @normalizer-ir
           deliveries = from bill as stored
               where stored.account_id == accountId
               yield { accountId: stored.account_id, banner: announcement }
        */
        int count;
        /* @normalizer-ir count = count from deliveries as delivery yield delivery.banner */
        return count;
    }
}
