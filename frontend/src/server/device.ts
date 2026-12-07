interface ScheduledBoot {
  enabled: boolean;
  time: string;
}

interface PostDeviceReq {
  id: number|null;
  name: string;
  mac: string;
  ip: string;
}

interface GetDeviceRes {
  id: number;
  name: string;
  mac: string;
  ip: string;
  order_num: number;
  authkey?: string;
  connected: boolean;
  scheduled_boot: ScheduledBoot;
}

