import normalizer.intrinsics.N;

class Profile {
    int score;
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    int score(int accountId, int[] tariff) {
        Profile reply = client.fetch(accountId);
        int total;
        /* @normalizer-ir
           total = sum from [0, N.length(tariff)) as i yield tariff[i + reply.score]
        */
        return total;
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
