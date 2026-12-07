import axios from "axios";

export type Role = "admin" | "user";

export interface Profile {
  id: number;
  user_name: string;
  role: Role;
}

export interface ManagedUser extends Profile {
  device_ids: number[];
}

export async function getProfile(): Promise<Profile> {
  const { data } = await axios.get<Profile>("/profile");
  return data;
}
